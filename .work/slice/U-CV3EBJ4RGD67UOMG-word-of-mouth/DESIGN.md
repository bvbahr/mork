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
3. **What a player does is seen by the mobs' rule of sight, once for a deed.** What persons do among themselves is seen
   by who is near. So nothing in the world depends on whether a player looks on.
4. **Telling has its own hours.** Every so often somebody tells one who is there the word that weighs most.
5. **What was taken carries a mark, and nobody knows it from the mark.** The goods are one's own to whoever has no word
   of the taking.
6. **A name goes only where somebody knew it.** Without it there are looks, and they can fit the wrong person.

## Deeds, and who can see them

Content's deed kinds, from slice/reasons, get:

| Field | |
|---|---|
| `seen` | whether others can see it. Waiting in vain isn't seen by anybody |
| `weight` | how long it is remembered, see "Memory" |
| `tells` | a rule: whether somebody tells it to whoever is there |
| `minds` | a rule: what learning of it does to the regard for the doer |
| `introduces` | whether those in it, and those who see it, know each other by sight from then on |

**Whoever did it knows it.** They get a word with themselves as the witness. So a person who waited in vain can tell of
it, and one who took something knows that, and content's rule says that they don't tell. Players hold no words.

**Who sees it.** For a deed that can be seen, each living person run by rules is asked, by number, at the moment of the
deed.
- *A person did it:* whoever is **near** sees it. That is whoever is at the same spot, or no further off along the ways
  than content's `near_m`. A spot that content calls `indoors` is seen only by those at it, and nobody there sees out.
  The ways between any two spots are measured at load, so near is the shortest of the sums over the ends of their ways,
  and for two on one way also the stretch between them.
- *A player did it:* the mobs' rule of sight (`perception.rs#Viewer`), with the eye, the facing, the field of view and
  the ranges of the witness's kind, against the player's body on that tick. The light on it is worked out once for the
  deed, or taken from the mobs' cache if that has this body on this tick. If it can't be worked out, nobody saw it, as
  with mobs.

A player's deed is carried out in the tick, between two calls of `advance`, where the bodies stand. A person's falls in
the middle of a call, and needs no body. So `advance` never asks for one, and a run without a world is the same.
Everybody who could see a player has a body, as the loader wants the persons' range of sight in full light to be less
than the interest.

**Being watched changes nothing.** What persons see of each other is the same with a player beside them and without. The
price is that somebody can see what happens behind their back. `near_m` goes along the ways and not through walls, and
`indoors` is there for the rest.

**What a witness gets.** Whether they knew the doer: they know them by sight, and by the look the doer has at that
moment. If not, the word has the doer's look and no name. In both cases it has the look of the thing it was about, if it
was one. A person's look is the actor's kind and look today. Once people wear clothes it is what one can see of them,
and that is a change of one type.

**Who learns what of it** is settled before anything changes: the doer, the one it was done to if they see it, and all
others who see it, each with whether they know the doer *as things stand*. Then they learn it, by number. Last, if the
kind `introduces`, all of these know each other by sight. That happens once, at the deed. Nobody who was away is
introduced, and no telling introduces anybody.

## Words

Each person run by rules has room for `words_each` words, content's, 32 for the first game. A row, 48 bytes:

| | |
|---|---|
| deed, witness | the two name it: one who saw it is one word |
| known, look of the doer, look of the thing | **the account:** whether the witness knew the doer, and what they saw |
| from, hands | who told it, nobody if seen or done, and through how many it came, 0 for the witness |
| when | when they learned it |
| differed: one, other | **their own note:** from whom they had the first two accounts that differed |
| fits | **their own note:** whom they took for the doer by the looks |

A telling passes on the account and nothing of one's own notes. The words of a person are in the order of deed and
witness. The deed's row has the doer, and **no rule gets it from there unless `known` is set.** One function answers
"who did it, as far as this word says", and nothing else in the rules' code reads a deed's doer.

**Learning** is one function, `learn(person, word)`:
1. *They have a word of this deed by this witness.* Then the accounts are compared, and nothing else of the two. If they
   differ and `differed` is empty, both sources go there and `otherwise` asks. After that the one through fewer hands
   stays, and of two alike the one that was there. The notes stay with either.
2. *They have none.* It needs a place, see "Memory". If it gets none, that is the end of it.
3. *It has a name, and this deed hasn't changed their regard yet.* `minds` gives by how much it does, never for a regard
   about themselves.
4. *They haven't learned of this deed before.* `saw` or `heard` asks. Whoever did it isn't asked for that.

**The deed's row keeps who has learned of it, and whose regard it has changed,** a bit for each person run by rules and
for each of the two. So whoever forgets a deed and hears of it again has a word of it again, and neither is asked nor
minds it a second time. The bits go with the deed, and then nobody can hear of it any more.

## Memory

A word weighs its kind's `weight` less content's `fades_per_day` for each day since the *deed*. At nought it is
forgotten, at that millisecond. If a person's room is full, the least weighty word goes, or the new one isn't kept if
that is the least. Of equal ones the older deed's goes, then the higher witness's.

The weight depends on the deed only, and not on who learned it when. So what is forgotten for its age isn't learned anew
from the next one.

**When the deeds' table is full,** the milestone's order holds: first all that nothing names. A row's why, what asks, an
errand, a mark, a regard and a word are what can name one. Then the oldest that only words name, with its words. Then
the oldest. This takes the place of the loader's bound in slice/reasons, where only rows named one. What a loss does
shows in the stats.

**When a word goes,** for its age, for room or with its deed, what hung on it goes in the same step: an ask of that word
is taken back, and whoever isn't asked for anything else leaves the count. An errand goes on, as the person has set out,
and a `tell` for it fails. A mark, a regard and a why stay without a deed. So nothing that is still to be done rests on
a word or a deed that isn't there.

**At an end** (the milestone's page) a person's words and the regards both ways go, and what was taken from them is its
holder's own. Nobody writes a regard about somebody who has ended, also not from an old word. A dead person learns
nothing.

## Telling

**When.** Each person has a moment every `talk_every_ms` of game time, spread by their number, so not all talk at once.
It follows from the clock and nothing is saved. If they are at a spot, one of the other persons there is drawn, from the
world's secret seed, the teller's number and the moment. Players are slice 6's.

**What.** Of the teller's words those are weighed, by their kind's `tells`, that are news to that listener:
- they have none by that witness
- or theirs is another account, and `differed` is empty
- or theirs came through more hands than this one would
- or it has a name, and the teller has a later place for that person than the listener

The largest is told, of equal ones the first. 0 or less is not told. It arrives with the teller as `from` and one hand
more, and with it the place and its time, if that is later. Nobody is told where they are themselves, and that is no
news to them. One word at a time.

The engine passes over what would tell the listener nothing. That isn't knowledge of the teller's: no rule gets it, and
it only saves a sentence.

**On the way** nobody tells anything. Two who pass each other see each other, and that is all.

**An errand's stop** can be `tell`. An errand that a word sent somebody on carries that word's deed and witness. Whoever
is found is told it, as the teller has it then, whatever `tells` says. If they have it no more, the stop fails.

## Regards

Each person has room for `regards_each` others, content's, 40 for the first game. A row, 40 bytes: about whom, how much
from -100 to 100, the deed that did most for it and by how much, the look they know them by or none, the role they know
them in or none, and the spot where they were last seen as far as this one knows, and when.

- *Content's acquaintances* are written into a new world: groups who know each other by sight, and a regard to begin
  with. These rows stay. The loader wants fewer of them than there is room for.
- *A new one* comes when they know somebody by sight, when `minds` gives something, or when they are told where somebody
  is. The last alone doesn't make them know that person by sight. If there is no room, the one nearest to 0 goes that
  isn't content's, of equal ones the one seen longest ago, then the higher number. If all are content's, the new one
  isn't written.
- **By sight is by a look.** If somebody changes theirs, those who knew the old one don't know them until something
  introduces them again. The regard stays, and is theirs again then.

**Looking about.** Each person looks every `look_every_ms`, spread by number like the talking, and as they come to a
spot. Persons they see by who is near. Players they see by the rule of sight, once the bodies stand on the tick into
which the look fell. Whoever they see is in one of two cases:
- *They know them by sight:* the regard keeps the role they have, the nearest spot and the moment. On a way that is its
  nearer end, and for a player the nearest in a straight line.
- *They don't, and have a word without a name whose look of the doer is this one's,* and whose `fits` is empty: this
  person goes there, and `fits` asks. They may be the wrong one. Nothing compares them with who did it.

## Finding somebody

A stop of an errand can be a person instead of a spot: `them`, or somebody the person knows in a role, by their own
regards and not by who has it today, the lowest number first. What is done there is `meet` or `tell`. Whom a stop is for
and until when it runs is written into the row as it begins, and stays.

**`them`** is one person, written into the row as the reason wins. The reason says which, all from the word that asked:
the `doer` as far as it says, the `witness`, the `teller`, or either of the two in `differed`. For `fits` the doer is
whom the word took for them.

**They go to the spot in their regard for that person.** Without one, to that person's home if they know them by sight.
When the regard gets a newer place they go there from where they are. An older one never gets in. Being told comes only
at a spot. A look may bring it on the way too, and then they turn there from where they are.

**Found** is whom they see and *know by sight*, by the look that one has now. Then the stop goes on to what is done
there. If they don't see them, they stay, and look and listen like anybody, until the stop's time is over. That time has
the walking in it, so it ends however often they are sent on.

**Not found** is a stop that fails, like any other: with nobody to go to or nowhere to look, at once, and else when its
time is over. It writes a deed of content's kind `not_found`. Then its `next` or `end` holds, and at `end` `failed`
asks.

Nothing here reads the other's row, but for the look at the spot. So in two runs in which that one turned off
differently, they do the same until somebody has seen something.

## What was taken

A stack's row gets its **mark**: own, or taken from a person, since when and by which deed. Entrusted goods are slice
9's. The mark is the last part of the table's order. For *taken* that is the person, so there is one row for each person
they were taken from.

**A mark is a fact, and nobody knows it from the goods.** Whoever has a word of the mark's deed knows it. To everybody
else the goods in their hands are their own, and those at a spot or in a chest are whoever's the place is. Their rules,
stops and payments go by that:

| | |
|---|---|
| `person.goods.*`, `here.goods.*`, and a leg that says *own* | goods with the mark own, and with marks they have no word of |
| `person.taken.*`, and a leg that says *taken* | goods with a mark they have a word of |

So nobody pays with what they know is another's by mistake, and whoever was given it in good faith can. An own row and
one with an unknown mark never differ for them, in a rule, a stop or a refusal. Whoever has forgotten the taking thinks
the goods are theirs. A stop says which of the two it means, *own* if nothing is said. For a player slice 6 says what
they know.

**Whose goods in a chest or at a spot are.** Content gives a thing or a spot an `owner`, or none, and says to which
roles it is `open`. Goods with the mark own there are the owner's.

**A taking** is an exchange in which goods, whatever their mark, leave a holder with an owner, for somebody who is
neither the owner nor of a role it is open to. It is decided there, and by nothing the caller says, so an errand's
`fetch` can be one too. The one exception is an exchange that the server calls *by right*: a deal, a payment, goods
fetched for a job (slice/trade-and-jobs). One deed `taking` is written, done to the holder's owner. All of the goods get
the mark of this taking, which names the giver of the job where they were entrusted and else the holder's owner, in
place of any they had, also when it named the taker. **So goods remember the last taking and no earlier one.** Whoever
takes them can't tell by them that they had been stolen before, wherever they put them, as nothing holds it any more.
The price: the one they were first taken from has only the word of it, if they have one, and no longer a mark on the
goods. Who takes back what was theirs has taken it from whoever had it.

**What becomes of a mark:**
- It goes along with the goods, whoever gets them and wherever they lie.
- Back with the person it names, or in a holder that is theirs, they are own.
- Two rows with one mark become one, with the later moment and its deed. Of two moments alike, the higher deed. Whoever
  holds the row knows of all of it or of none, by that deed. That is the price of one row for each person.
- `wears_off_ms` after its moment it is own, at that millisecond.
- If there are more rows, entrusted ones aside, beyond one for each holder and item than there is room for marks, the
  one with the earliest moment in the world becomes own and joins what is own there, until they fit. Of equal ones it is
  the first in the table's order. The stats count each. Nothing else ends a mark before its time.

**Which rows a leg takes.** The legs are put in one order first: giver, item, own or taken, taker. Legs alike in all
four are added up. Then each takes from the rows it means, the mark own before others and those by the person's number.
So the order in which the caller names them makes no difference. The whole outcome, with its marks joined, is worked out
before anything is written, and the deed is written with it or not at all.

**No refusal comes from a mark *taken*.** What is entrusted has ordinary rows, one for each holder, item and job
(slice/trade-and-jobs). They are left out of the pairs below and of the room for marks, and are added to the pairs'
number wherever that is held against a line. The exchange's lines for stacks, those a join keeps to, what is kept back
for newcomers and the reader's all count pairs of holder and item, whatever marks they have. The reader holds the rows
beyond that against `capacity.marks`, and refuses two alike in holder, item and mark. Rows for further marks have room
of their own in the table, `capacity.marks`. An exchange never asks whether it is there, as the earliest mark gives way.
The room it works in is one for all legs: as many rows as the table can have, and one more for each leg, as a leg splits
one row at most. The earliest marks give way after that, on the outcome.

## Whose a thing seems to be

A thing's row gets its owner, its look, and `known_as`: a person, and the look the thing had when it was known as
theirs. `whose(viewer, thing)` is the milestone's rule:
1. Of the viewer's words of it changing hands, the one of the latest deed counts, and of several witnesses' the one
   through the fewest hands, then the lower witness's. No older one is asked.
2. If its look of the thing is the one it has now, it is whom that word names, and nobody if it has no name. If the look
   is another, nobody.
3. Without such a word it is whom it is known as, if the thing has the look of `known_as` and the viewer knows that
   person by sight. Else nobody.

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

A reason names the kind it means. The row has one *word* for each, by deed and witness, and everything a rule reads of
it and `them` comes from that word alone. No rule falls back to the deed. If a second comes before the turn, the one of
the weightier kind stays, and of two alike the later. The other word is known all the same, and only this turn doesn't
ask for it. Whether a deed was done to them is `word.to_me`, for the reason's rule.

| Name | What | Who may read it |
|---|---|---|
| `them.known` | whether the word has a name, or for `fits` a person | `Weighing`, `Minding`, `Telling` |
| `them.regard` | how they stand to them, 0 for nobody | the same |
| `word.hands`, `word.witnesses`, `word.to_me`, `word.minutes` | how near, how many saw it as far as they know, whether it was done to them, how long ago | the same |
| `to.regard`, `to.did_it`, `to.suffered_it` | the listener. The second only by a name in the word | `Telling` |
| `counts.*` | content's counts, about them | `Weighing`, `Telling` |
| `person.taken.*` | goods they carry that they know were taken | all of slice/reasons but `Daily` |

`Minding` and `Telling` are new envelopes, both int, and give 0 if they fail. They may read `person.numbers.*` and
`chance` too. An envelope has at most 64 names, so the loader adds up what content's own come to and refuses more, by
the name of the envelope.

## In the order of a millisecond

Slice/reasons has five lines and "whoever is ready tries". Three come in:

| | Event |
|---|---|
| before 1 | marks wear off, then words are forgotten |
| in 1, right after an arrival | that person looks about |
| after 4, the hours | those whose time it is look about, then those whose time it is tell |
| at once, wherever a deed is written | those who see it learn it, before the next one tries |

- *A mark that wears off* changes what its holder has, so it makes stops and waits ready like an exchange. So does
  learning or losing the word of a taking whose goods one holds or stands before.
- *A look and a telling* take no turn. What somebody learns is known at once, and what they do about it has its turn.
  Their moments follow from the clock and the person's number, and a call takes those after `from_ms` and up to `to_ms`.
  So none falls out or comes twice at a cut.
- *What asks during somebody's own turn* stays. The turn clears the bits it began with, and what came since has a new
  place in the count.
- *A changed start* (slice/reasons, "A start") first does what a new `fades_per_day` or `wears_off_ms` makes overdue,
  and then holds its rounds.

## Content

All in `society.json`:

| Field | Kind |
|---|---|
| a deed kind's `seen`, `weight`, `tells`, `minds`, `introduces`; the kinds `taking` and `not_found`; `fades_per_day` | tuning |
| `near_m`, `look_every_ms`, `talk_every_ms`, `wears_off_ms` | tuning |
| `words_each`, `regards_each`, `capacity.deeds`, `capacity.marks` | tuning, in `server.json` |
| `counts`: key → kind, by whom, span | tuning |
| a spot's `indoors`, `owner`, `open` | tuning |
| a thing's `owner`, `known_as`, look | new worlds only |
| `acquainted`: groups with a regard | new worlds only |
| a stop at a person, and `meet` or `tell` there | structural, as stops are |
| a reason's `them` | tuning |

`owner` is a person content names. A house comes with slice 9. The loader refuses a kind that can be seen and weighs
nothing, a spot that is open to a role without an owner, `look_every_ms` or `talk_every_ms` under a game minute, and
what slice/reasons refuses of names and rules.

## The save, and how large

`FORMAT` rises. Words and regards are sections of their own, by person. The reader refuses a word whose deed isn't
there, two with one deed and witness, one learned before its deed, hands of 0 with a teller, a regard about oneself, two
about one person, a mark of a person that isn't there, a mark on goods that are with that person, and rows out of order.

| Table | Rows | Size |
|---|---|---|
| words | 64 × 32 of 48 bytes | 98 kB |
| regards | 64 × 40 of 40 bytes | 102 kB |
| stacks, at 48 bytes instead of 16, with 512 for marks | 4,608 | 221 kB |
| deeds, with their two bits for each person | 1,024 of 80 bytes | 82 kB |

A person's row grows by some 50 bytes, so it is over the 256 the milestone reckons with, by about as many.

## What it costs

| | Reckoned |
|---|---|
| A look: one's 40 regards by distance, and one's words for a look | 0.3 µs, and one walk of sight for each player near |
| A telling: up to 32 rules | 13 µs, and 64 of them in `talk_every_ms` |
| A deed of a person's | 64 distances, under a microsecond |
| A deed of a player's: a light, and a walk of sight for each witness near | the light is the dear part, some tenths of a millisecond. One for each player that takes something in a tick |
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
| Sight by bodies for persons too, where they have one | it was in the first version of this page. Then a player who stands by changes who knows what, and a wait or a search with it |
| Sight by place for players too | whoever hides behind a wall or in the dark would be seen |
| Sight for bodies all the time, as for mobs | the light on each body every fourth tick, for deeds that come a few times an hour |
| A refusal for goods with a mark one doesn't know | whoever pays in good faith would learn of a theft from their purse |
| The mark as what people know | then goods would turn into stolen ones when somebody talks |

## Tests, and what would disprove it

`mork.test.society` gets a taker, a keeper with a shelf that is hers and open to one role, a constable's role, three who
stand about, a stranger nobody knows, a spot indoors, and two looks for a thing.

| Test | Disproved by |
|---|---|
| Taken with nobody by, in a hundred seeds of thirty days | a word of it with anybody but the taker; the taker's own told on |
| Somebody is given goods that were taken, in two runs of which only one has the taking, and nobody tells them | a name in an envelope, a payment, a refusal, a stop or a decision of theirs that differs. Told of it, one that doesn't |
| Every word of the long run, followed back in its log | a telling that isn't there, one between two who weren't at one spot, a witness who wasn't near, hands that don't agree with the steps, a note of somebody else's |
| Two on one long way, a metre apart and far apart, and on two ways that meet | a deed not seen, or one seen, against the shortest way between them |
| The witness doesn't know the doer. Every name an envelope has is read, and `them`, in two runs in which the doer is another person of the same look. With a second witness who does know them, and an ask by the first | any answer that differs between the two; the second's name in the first's ask |
| The same, then the doer changes looks, and somebody else has the old ones | `fits` for the doer, or none for the other |
| A thing with the look it had, with another, and with the first again; before a viewer with a word, one without, and one whose word has no name; over a restart | another answer than the one the test lists for each of the nine |
| Words, marks and regards against a simple second account of the test's own, over a million drawn steps: learning, telling, taking, swapping, wearing off, forgetting, ends | any row that differs |
| A memory of one: a deed, a weightier one that pushes it out, that one's end, a cut, and the first told again. The only witness with a name replaced by another | a second ask or a second change of the regard |
| The deeds' table full with each kind of thing that can name one, down to the last; a word that goes before its turn, during it and on the way to a `tell`, each over a cut | something that names what isn't there; a why that changed; a stop that tells of it all the same |
| A hundred takings from one, swapped, through a chest, an end and a save; from two; two lots joined in both orders; back with the owner and into the owner's chest; from as many as there are persons | another number of rows, another end than `wears_off_ms` after the last, a mark on the owner's own |
| Goods taken from one, then out of another's chest by a third. The third puts one in the first's own chest, where an older one lies that somebody else took from the second, and beside it one that never was the first's. With the table full, every row moved at once and one split, with no two that join | a refusal; a mark that doesn't name the second, or no deed done to them; anything the third can read that differs from goods that hadn't been taken before; a mark that is left when it is back with the second, or gone when it is with the first |
| Two alike payments, one with a mark the payer has no word of, at the exchange's last line for stacks; then with the room for marks full, one lot split among several holders, a save, and a newcomer | one refused and the other not; another mark gone than the first in order; a save that isn't read; no seat |
| Legs that share a giver and an item, in every order, with two takers and several marks | an outcome that depends on the order; a deed though it was refused |
| The same goods taken by the owner, by a role it is open to, and by an errand's `fetch` of another | a mark or deed for the first two, or none for the third |
| Three who saw it tell a fourth; one tells it three times | other than three words, or than one; a reason that wants two witnesses won in the second |
| Two accounts in both orders, nearer and equal, told ten times each, over a restart; then told on to a third; a deed told to whoever did it | another one that stays; not exactly one `otherwise`; a source missing; a note with the third; a regard about oneself |
| An introduction with the one it was done to there and away, and told on | somebody away or told who knows a face; a witness who had the name because of the deed itself; a regard about oneself |
| Sent to somebody who then goes one way or another; told something older and newer at a spot on the way, also about somebody they never met; seeing them from half way; that one with changed looks at the very spot; a role that has passed to another unseen; sent on until the time is over; a cut in each | a difference before anybody saw anything; a turn for the older, none for the newer; found by another than their look; another deed or ask at the end than the test lists |
| A count one millisecond before and at the end of its span, over a restart, and with a word forgotten | another figure than the words give |
| A course where persons take, tell, search and take each other for somebody, with a player who walks along and without | any bit of a person's row, word or regard that differs, but for those about the player |
| A player takes something: in the open, behind a wall, in the dark, behind a back | anybody who sees it other than the mobs' rule says |
| A wait fulfilled by a mark that wears off; a deed learned in one's own turn; each line of the table at one millisecond with a cut there | in vain; an ask lost; any bit that differs |
| Runs by ticks, by odd spans, by hours and with cuts, as in slice/reasons | any bit that differs |
| Each of the reader's and the loader's refusals | one that loads |

**Planted faults,** each of which must turn a test red: a rule that reads the deed's doer; the look compared with the
doer's now and not with the word's; the weight by when it was learned; the regard changed for each witness; `hands` not
counted up; a place that is kept though it is older; the place read from the other's row; a mark joined with the earlier
moment; `person.goods` that goes by the mark; the introduction before it is settled who knew the doer; telling on the
way; a turn that clears what came during it.

**No heap** in a telling, a look and a taking, under the counting allocator.

## Steps

Each is one merge that builds and passes.

1. **marks:** the stack's mark, owners, taking, wearing off. After goods-of-persons. The goods' table is measured
   with the longer row first.
2. **words:** learning, memory, sight by place, the deeds' table full, `saw`, counts. After slice/reasons' step 2.
3. **telling-and-regards:** the hours of telling and looking, regards, by sight, `heard`, `otherwise`, `fits`.
4. **finding:** a person as a stop, `not_found`, and whose a thing seems to be.
5. **eyes:** players seen by the rule of sight, its light and its measurement, the course with and without a player, the
   demo.
6. **words-saved:** the sections and the reader's refusals. It comes with each of the steps before for its own rows, and
   this one has the cuts at drawn moments and the hundred seeds in the daily run.

## What it asks of others

- *Slice/reasons:* the loader's bound on deeds goes, a deed's own doer gets a word, and a turn clears only the bits it
  began with.
- *Goods:* the row of 48 bytes, room for marks, lines that count pairs of holder and item, legs that say own or taken,
  and an order for them.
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
