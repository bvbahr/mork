# trade-and-jobs: stock, debts, and work taken by one

What the milestone's DESIGN.md says under "Goods", "Debts, jobs, works and allowances" and "An end" holds. This page
says how it is built, on slice/goods (the exchange and the settlement), slice/reasons (asks, errands, the one clock),
slice/word-of-mouth (marks, deeds) and slice/use-and-ask (what is open to a player).

## The shape in short

1. **A trader's offer is content, and whoever comes takes it or leaves it.** Persons and players take the same offers
   by the same function.
2. **One deal has one price.** The price goes by the stock in steps. A deal is "up to so many at this price", and ends
   where the next step begins. So what was shown is what is paid.
3. **A debt is a row with a moment.** Loans, tabs, deposits, rent and wages are three forms of it.
4. **A job holds its own money.** The fee is set aside as it is written, and money for buying beside it. Every ending is
   one settlement.
5. **A firm deals by its keeper, and only while the keeper stands there.**
6. **A player's character is hungry by the same function as everybody.**

## Money

Content names one item as `money`. The loader wants its size to be 0. So paying, a fee and a refund never fail for want
of room, and only for want of money.

## Firms and posts

**A firm** is a row of the persons' table in a range of its own behind the characters', `capacity.firms` of them. It
is made with a new world. Content gives each a `chest`, a thing that holds its money and whatever a settlement gives
back, and up to four holders as its `stock`, in order. All are the firm's own, as `owner` in slice/word-of-mouth.

**A post** has a row: who has it, or since when it is free. Content gives its key, its role, its spot of work, its firm
if it has one, and who has it in a new world. Firms and posts are structural: a save with other keys is refused. A firm
is no house: slice/spots names the buildings, by keys of their own.

**The keeper** is looked up in the post's row each time something is asked. Nothing copies it. `give_post(post, who)`
is the one function that writes the row. In this slice only a test calls it: ends come with slice 12, and taking up
other work, with its role and day, with slice 17. Here it moves the right to act and nothing else.

A firm has no turn, need, day, kit or word. Whatever would ask it asks its keeper. Without one the bit isn't set, and
nothing is kept for the next: a new keeper sees the firm's debts and stock by the names below, at their own hours.

## Deals

**A trader** is a post, or a role without a firm. With a firm the goods and the money are the firm's. Without one
they are what the person carries.

**Open** is a trader whose step of the day says `deals`, who stands at its spot and is on no errand. Nobody else deals,
whatever is on the shelf.

**An offer** is an entry in the trader's list, 24 at most:

| Field | |
|---|---|
| `sells` or `buys` | an item |
| `lot` | how many make one, 1 if nothing is said |
| `at_once` | how many lots can be asked for in one deal. It is content's, the same for everybody |
| `steps` | up to eight pairs: from this stock on, this price for a lot. The first is from 0, and prices fall as stock rises |
| `of` | `taken`: buys what the seller says was taken. Else nothing is said about it |
| `rule` | who gets it, in the envelope `Dealing` |
| `allowance` | a key, see below |
| `tab` | a kind of debt it can be put on, and how much at most |

Of several offers for one item and direction the first counts whose rule says yes. So a friend's price is an entry
above the usual one.

**The stock** that a price goes by is all that the trader's stock holders have of the item, together, whatever its mark,
but for what is entrusted. So each deal moves it by exactly what changes hands, and nothing anybody learns moves it.
*What is sold* is another question: only what the trader takes for their own. The holders of a stock are all different,
and `money` can't be on offer.

**One deal, one price.** Somebody asks for up to so many lots at a price. The server goes through them one by one, each
at the price of the stock it finds, and ends before the first that has another price, or for which goods, money, room
or allowance are wanting. What it has got to is one exchange, and the answer says how many it was. None at all is a
refusal. So nobody has to add up steps, and nobody is told beforehand how far it would go.

**Nobody can pump money out of a trader.** Where one trader both sells and buys an item, the loader wants the same lot
for both, and for every stock `s` at which a step begins or ends on either list, `buys(s − lot) ≤ sells(s)`, over every
pair of such offers. Offers for taken goods are among them. Then selling back what was bought never gains, whatever the
order: each lot moves the stock by one stretch of one line, and that stretch costs at least what it brings. Two traders
with different prices are a living, and allowed.

**A deal is one exchange:** money one way, up to four legs of goods the other, from the stock holders in their order.
What a firm buys goes into the first of them that has room for all of it. The allowance is counted in the same step,
and so is the tab, or nothing is.

**Marks.** What is paid with is the payer's own. A seller names own or taken goods, as slice/word-of-mouth has it. An
offer without `of` takes either, and nobody says so: what the trader doesn't know they don't learn here. Goods keep
their mark. Entrusted goods can't be named in a deal.

**By right.** Slice/word-of-mouth calls it a taking when goods leave a closed holder for somebody it isn't open to. A
deal, a payment out of a chest, and goods fetched for a job do that too, with whoever may give them agreeing. The server
builds these exchanges itself and calls them *by right*: they are no taking, write no such deed and leave marks as they
are. No request from a client can say so.

**Allowances.** A row for each key: how much is used, and the moment it was last begun anew. Content says what is
counted, `money` or `amount`, the most, and when it begins anew: an hour, and the days of the cycle. All offers that
name the key share it. It is begun anew when the latest such moment is later than the row's, worked out when somebody
asks. So it doesn't matter how often that is, and a restart neither forgets nor renews it. A cut writes it brought up to
its moment.

**What a rule of an offer may read:** the trader's `person.numbers.*`, `day.*`, and of the other `to.regard` and
`counts.*`. No `chance`, as an offer mustn't flicker while somebody looks at it. It says no if it fails.

## Persons who deal

Stops of an errand, beside those of slice/reasons:

| Do | At | Done when |
|---|---|---|
| `buy` an item, at least and at most so many, no dearer than `dearest` | a spot | they have it, in as many deals as it takes |
| `sell` the same, no cheaper than `cheapest`, own or taken | a spot | the least is sold |
| `borrow` an offer, `put_in` or `draw_out` money | a spot | done once |
| `pay` what is due of a kind | a spot or a person | nothing of it is due any more |
| `collect` what is late | a person | nothing of it is due any more |
| `buy_debt` | a spot | they have one |
| `write` a job of a kind | a spot | its row is there with its fee |
| `hang` it | a board's spot | it hangs |
| `take_job` | a board's spot | they have one |
| `do_job` | wherever it says | see "Jobs" |

- They deal with the open trader at that spot, the lowest number first if there are two.
- A stop is made ready by what makes one ready in slice/reasons, and here also when a trader opens or shuts there, when
  a job is hung, and when an allowance begins anew. Shutting makes nobody's stop fail: they wait until their time is
  over.
- *Two deals of one stop* follow each other at once while the least isn't reached and the price allows. Each moves at
  least one lot, and the most bounds them.
- **It still comes to an end.** A stop is done once, and a deal of a stop only brings it nearer to its most. So the
  argument of slice/reasons holds.

## Debts

**A row** has debtor, creditor, kind, `amount` (all that is owed), `due` (how much of it can be asked for now), the
instalment, the next moment something falls due, the moment what is due is late, whether it is late, and the deed it
came from. Either side can be a firm.

**Three forms,** and content's kind says which:

| Form | Such as | At its moment | Row goes |
|---|---|---|---|
| `loan` | a loan, a fine | `due` grows by the instalment, at most to the amount. After that no moment comes any more | when the amount is 0 |
| `account` | a tab, savings | the whole amount is due. Or `on_demand`: always all of it, and never late | when the amount is 0 |
| `standing` | rent, wages | amount and `due` both grow by the instalment, up to the kind's `most` | never by paying |

- **The moment** is an hour and the days of the cycle. A loan can instead have `first_after_ms` from its beginning and
  `every_ms` from the moment before, both at least 1. It is written into the row, and the next one as this one comes.
  The clock takes every moment up to `to_ms`, one after the other. So each comes once, also with a step of days. A
  changed content counts from the next on.
- **Late** is what is still due `late_after_ms` later. The row has that moment too, written as something falls due. When
  it comes it is struck out, whether or not anything is due. If something is, a deed of content's kind is written, by
  the debtor to the creditor. The loader wants `late_after_ms` to be at least 1 and below the shortest gap between two
  moments. `late` stands until nothing is due.
- **How much one can owe.** Accounts and standing debts have a `most`. What would go on an account beyond it is refused.
  What a standing debt would grow beyond it is not owed, and the stats count it. A loan is as large as content's offer,
  and a sale whose sum wouldn't fit the field is refused.
- **There is no interest.** Whoever lends says what is given and what is owed: 10 for 12. A sum that grows by itself can
  be a standing debt.
- **One account** for a pair and kind: the second time adds to it. Of loans a pair can have several, unless the lender's
  rule says no.

**What traders do with debts** is in their list too, with a rule each: `lends` (kind, gives, owes), `keeps` (an
`on_demand` account that somebody puts money into), `collects` (kinds one can pay there), and `sells_debts`: late ones
of a kind, for how many hundredths of the amount, what kind they become and how many hundredths of the amount are owed
then, both rounded up. What is sold is a loan or a tab, and *it becomes a loan*, so it never meets an account that the
buyer has with the debtor already. The debtor can't buy their own.

- **Lending** is one step: the money goes over and the row is written. If the debts' table is full, neither.
- **Paying** is one step: money from debtor to creditor, and `amount` goes down by it, and `due` by the same or to 0.
  One can pay more than is due and never more than is owed. It is done with the creditor or their keeper at the same
  spot, or met. A firm takes money only while its trader is open.
- **Drawing out** is paying from the other side: the creditor asks, and the firm's chest pays. If it has less than was
  asked for, nothing is paid, the stop fails with its deed, and a player is told so: it is their money.
- **Being asked.** Whoever comes to `collect` finds the debtor. One run by rules pays what they carry of their own, up
  to what is due. A player is told by a line and pays or doesn't. So a debtor who doesn't want to pay has to keep out of
  the way, or their money elsewhere, which are errands.
- **A sale** is one step: the price goes over, the old row goes, and the new one is written into its place with a new
  number, with the new kind's instalments and moments. So the table needs no room for it. What was about the old row
  deals with that (see "Jobs").

**What asks.** Two more, for slice/reasons' list: `due` as something falls due, for the debtor, and `late` for both
sides. For a firm it is its keeper. The row has one debt for each, the largest of what came, and only that one is read:
`debt.amount`, `debt.due`, `debt.owed_to_me`, `them.regard`. At any time a rule may read `owes.*` and `owed.*`, for each
kind what is due from them and to them, and a keeper `firm.owes.*`, `firm.owed.*` and `firm.goods.*`, while they
stand at their spot of work. So a debt that can't be paid is a reason like hunger.

**Both sides know it.** That a payment fell due or was missed isn't seen but reckoned, so both get their word of it
wherever they are. All else about debts happens with both there, or with a job's taker for one of them.

## Jobs

**A kind** says what it is about, which decides what doing it is:

| About | Doing it | What can take the target away |
|---|---|---|
| `goods` | all of them are handed in where they were wanted | nothing: their loss has an ending of its own |
| `debt` | the last of what is due is paid *through the taker* | paid otherwise, sold, a side gone |
| `person` | the taker meets them, and tells them the deed the job came from if there is one | they are gone |
| `thing` | the taker's step or stop gives it the look the kind names | anybody else does, or it is no more |

**Through the taker** means that the debtor pays while the taker stands there and asks for it. It is one payment by
right, from the debtor to the creditor, wherever that one is. The taker never holds the money, as nobody could say
whose it was if they were robbed. A part goes to the creditor too, and the job stands. Only when nothing is due any more
is it done, and the fee is paid once and whole.

**Four stages:** *written*, *hung*, *taken*, and for goods *fetched*. A row that has ended is gone.

**Written.** The fee is worked out by the kind's rule in the envelope `Fee`, a whole number, from the giver's numbers
and goods, the day, and `job.distance_m` along the ways. 0 or less, or a failure, writes no job. It is written where the
money is: a firm's by its keeper at the spot of work, from the chest, a person's anywhere, from what they carry. One
exchange moves it to the job, which is a holder. Then the giver walks to the board and hangs it. So a keeper needn't
carry the firm's money, and nobody reads a job before it hangs. One that never gets there lapses.

**Money for buying.** A `goods` job says where the goods come from:
- *a holder of the giver's:* the taker is given them there
- *a trader:* the job buys them, at the offer the giver's rule would get. For that the kind has an `outlay`, the most it
  may cost, set aside with the fee. All lots are bought in one exchange, each at the price of the stock it finds. If
  the amount isn't whole lots, the last part of one costs as much as a whole one. So a job from before a lot was changed
  can still be done. If that is dearer than the outlay, or the trader hasn't as many, nothing is fetched. This exchange
  is the only one that spends an outlay, and the server alone builds it: the price goes from the job's entrusted row to
  the trader, who has it as their own, and the rest stays entrusted with the job.

A job then holds two rows of money. The fee has the mark own, the outlay the mark entrusted for this job. So they are
never one stack.

**Entrusted rows are rows like any other.** Each counts against the stacks' ordinary line, for the exchange, a join and
the loader, and none ever gives way. The room for marks is for *taken* only. So the exchange that writes a job asks for
two rows, and is refused without them.

**A settlement of a job** is slice/goods' with a narrower choice: the rows of one holder *with one mark*, to one
receiver, with the mark they have from then on. Fee, outlay and goods are one such call each.

**Hung.** Whoever stands at the board may take it, one. Persons weigh what hangs there by the envelope `Choosing`, a
whole number each: `job.fee`, `job.distance_m`, `job.minutes_left`, `job.kind`, `them.regard` for the giver, and their
own numbers and goods. The largest above 0, of equal ones the lowest number. Content bounds how many one can have,
`jobs_each`. A taken job is off the board.

**Two for one job:** the first in the order of the tick has it. The other sees it gone, and is told that somebody was
faster if it still hung when their screen showed it.

**Fetched** is all of it or nothing, in one exchange by right, and the goods get the mark *entrusted for this job*, in
place of any they had. As with a taking, goods remember one thing and nothing before it. So a kind's
amount must be something a person can carry. Several trips are several jobs.

**Doing it** for goods asks for all of them at hand, on the taker who stands where they are wanted. If some are missing
it is refused, and that says only that not all are here. What became of the rest shows at the job's end.

**Its time.** `hangs_ms` from the writing on, and from the taking on `within_ms` anew. At that millisecond it is too
late, after everybody who could still do it on that millisecond has tried.

**The endings** are the milestone's table, by one function `end_job(job, ending)`:

| Ending | Fee | Outlay left | Goods |
|---|---|---|---|
| done | taker | giver | the holder they were wanted at |
| too late, given up, nothing left to do | giver | giver | *taken* from the giver, by a deed of the taker's |
| the same, and less is left in the world than was fetched | giver | giver | what is left, as above |
| giver gone | the giver's goods | the giver's goods | the holder's own |

- All are settlements, so they need no row, no room and no larger amount. "The giver" is a firm's chest, or the person,
  wherever they are, or their body.
- The outlay goes back as the giver's own. The goods are found by the mark, over the whole table but for what the job
  itself holds. That is one pass over 4,600 rows, for each ending.
- A mark *taken* that comes about here counts against the room for such marks like any other, and the earliest gives
  way.
- *Nothing left to do* is asked by every function that takes a target away: a debt paid or sold, a look given, a person
  or a thing gone. It asks for each job about the target first whether this very thing, done by the taker, was the job.
  There are at most as many as there are jobs, and they are ended in the order of their numbers, before anything else
  happens.
- The taker's own end (slice 12) puts the job back on the board if nothing was fetched, and else ends it.

**The taker is told at once how it ended,** a person by the ask `job_over` with its deed, a player by a note. It names
the ending and nothing behind it. Like a payment that falls due, they know it without having seen or heard it.
The other way is a person who carries a sack for a day to somebody long gone. A player would take that for a fault.

**Entrusted goods** can be put down in anything the taker can open, and taken up again. The exchange takes such legs
from nobody but the taker, and gives them to nobody else. If putting some down
needs a row more and there is none, that is refused, which only ever meets the taker. If somebody else takes
them it is a taking like any, with one difference: the mark names the giver and not the owner of the chest. They no
longer count as entrusted, so the job can't be done with them any more.

**A person who has a job** goes on by `do_job`: to where the goods are, then to where they are wanted; to the debtor; to
the person, by slice/word-of-mouth's "Finding somebody"; to the thing's spot. Each part is a stop with content's time.
If one fails the stop does, and the job is still theirs until its time is over or they `give_up`, which a reason can
do.

**A shelf that is empty** is nobody's knowledge until the keeper looks. At their own hour they stand there and read
`here.goods.*`, or `firm.goods.*`, and `jobs.*`, how many of a kind the firm has open. That is a reason with an
errand: write, hang, come back.

## A player

**A person's view** gets two pages more, asked for by `page`: *trade* and *accounts*. They are there only while the
person is an open trader, or the player owes them, or has a job to collect from them.

| Page | A row | What one can do |
|---|---|---|
| trade | item, sells or buys, lot, price, `at_once`, whether it can go on a tab | `buy`, `sell` with up to how many lots, the price shown, own or taken, tab or not |
| accounts | a debt between the player and them or their firm: kind, amount, due, when it falls due; what they lend and keep; debts for sale | `pay`, `draw_out`, `put_in`, `borrow`, `buy_debt`; `collect` for a job |

**A board** is a thing that opens, with a page of what hangs there, 8 rows: the kind's title, what and how many, from,
to, how far, the fee, until when. `take_job` names the job and its fee.

**What the player has in hand** is one more thing that can be opened, from anywhere, as the notes are. Until it is, the
client has nothing of it, also after a rejoin: their jobs, with what is to be done next, where, and
until when, and what they owe and are owed, as last known. `fetch`, `hand_in`, `give_up`. The first two ask that the
holder is in reach and in sight, by slice/use-and-ask's checks, and for a trader's goods that the trader is open. If not
the answer is `not_here`. That is no secret, as the job says where. `hand_in` needs no right to look into the holder.

**Refusals.** First the four checks and `nothing`. Then `changed`, if price, fee, or what is due isn't as shown. Then
what is the player's own: too little money, no room, too many jobs, somebody was faster. Whatever is the trader's is one
refusal, `wont`: no room, no money, enough bought for this time, no credit. An offer stays in the list when nothing of
it is there, and asking for it is met with `wont` like the rest. So the stock is never told, and the price is, which is
what it is for. Who gets fewer than they asked for, at a price that hasn't changed, has learnt that by dealing.

**A client that hasn't opened one** has nothing about jobs, prices or debts. All of it is worked out and compared as
slice/use-and-ask does, what the player may see first.

**An answer that costs.** A topic may have a `price`. The view says it. Asking pays it in the same step, and only if
there is something to say.

## Hunger, for a player too

A character's row has the same `numbers` as a person's, from content's `newcomer`. Their needs run by the same function
while their player is there. What they do while the player is away is slice 10's to settle; until then they stand still.
There are no turns, reasons or daily rules for a character.

- **Using up** is `use` an item, from what they carry, by slice/reasons' function.
- **What the player sees:** the needs content calls `shown`, as whole numbers, sent when one changes. They are the
  player's own, so nothing has to be open. The base game's script draws them.
- **What an unmet one does:** a need's level may have `room_percent`. From that level on whoever has it carries only so
  many hundredths of `person_room`, persons and players alike, the lowest of all such. What they already carry stays
  with them, by the rule for whoever is over. What it does to a blow comes with slice 12.

## In the order of a millisecond

| Slice/reasons' line | Gets |
|---|---|
| before 1 | an allowance begins anew |
| 3, a wait is over | a job's time is over; what is due is late |
| 4, an hour | something falls due |

"Whoever is ready tries" stands before a time is over, as with waits. So a load handed in, or a debt paid, on the last
millisecond is in time. Among themselves jobs go by number, then debts. A player's intent is carried out between two
calls of `advance`, in the order of the characters' numbers and for each in the order they were sent.

## Content

All in `society.json`:

| Field | Kind |
|---|---|
| `money`, `firms` with chest and stock, `posts` with role, spot and firm | structural |
| who has a post, `debts` at the start | new worlds only |
| a trader's offers, `lends`, `keeps`, `collects`, `sells_debts` | tuning |
| `allowances`: key → what is counted, most, hour and days | keys structural, the rest tuning |
| `debt_kinds`: key → form, moment, instalment, `late_after_ms`, deeds, name | keys and form structural |
| `job_kinds`: key → about, from, to, item, amount, board, fee, outlay, times, deeds, texts | keys and about structural |
| `jobs_each` | tuning |
| a step's `deals`; the new stops | as steps and stops are |
| a need's `shown`, a level's `room_percent`, `newcomer`'s numbers | tuning |
| `capacity.firms`, `.debts`, `.jobs` | tuning, in `server.json` |

A job's row has its item, amount, from, to and fee as agreed. So all of a kind but its key and what it is about can
change under a save.

The loader also refuses, by file, key and place: money with a size, money on offer, a stock with a holder named twice,
steps that don't fall, a pump, a sale that becomes no loan, an account or a standing debt without a `most`, a trader
with a `deals` step and nothing on offer, a stock holder of another owner, a post named by two, a firm without a post,
a job whose goods can't lie where they are wanted, one whose amount a person with nothing on them can't carry, one whose
trader sells no such item, and an errand that hangs a kind it hasn't written before.

## The save, and how large

`FORMAT` rises with each table. The reader refuses: a debt or a job with a side that isn't there, one between somebody
and themselves, `due` over `amount`, a stage without what belongs to it (a taker, goods, the fee's row), an entrusted
mark of no job, a holder that is no job, and money in a job that isn't its fee and outlay.

| Table | Rows | Size |
|---|---|---|
| firms, as persons | 16 of 320 bytes | 5 kB |
| debts | 256 of 64 | 16 kB |
| jobs | 64 of 128 | 8 kB |
| posts, allowances | 32 and 16 of 24 | 1 kB |

## What it costs

| | Reckoned |
|---|---|
| An open trade page: 24 rules and as many stocks | 10 µs a tick for each player that has one open |
| A board: 64 jobs looked through | under 1 µs |
| A choice at a board: 64 rules | 25 µs, on a turn of a stop |
| An ending: one pass over the stacks, and one insertion or two | 5 to 100 µs |
| The clock: the next moment of 256 debts and 64 jobs | kept beside the rows, as one earliest moment for each table |

No heap, as everything has its room from the start.

## What else was weighed

- *Prices by a rule for each unit,* any formula. Then the loader couldn't show that nobody can pump money out.
- *One total over several steps.* It needs the client to know the steps, or a question for every number typed.
- *A fee paid by the giver at the end.* Then a giver who went broke has cheated somebody. The milestone has settled it.
- *A firm's job written at the board.* The keeper would have the firm's money on them, and it would need a mark of its
  own.
- *Partial loads.* A count of what was fetched, handed in and lost, for each trip. Several small jobs do the same.
- *Interest that runs by itself.* Rounding by the day, and nothing in the game that needs it.
- *Players who trade with each other by a screen.* They can use a chest. It can come when somebody misses it.
- *A trader who recognises stolen goods as they are offered.* It would tell an honest seller of a mark they can't know.
  A trader who has heard of a thief can refuse the thief, by the offer's rule.

## Tests, and what would disprove it

- **Two accounts.** After every draw of a random run the book's balance, slice/goods' account of who has what, and a
  second one of who owes whom, kept by the test from the calls alone.
- **The pump:** 10,000 random pairs of lists that the loader takes. For each a search over all orders of deals up to a
  stock of 40, with own and taken goods and marks that join, finds no gain. The same search finds one in each of a table
  of lists that it refuses.
- **A job's life,** each stage crossed with: a restart, a rejoin, the taker's `give_up`, its time over on the same
  millisecond, its target gone on the same millisecond by the taker and by another. The fee ends with exactly one side.
- **Each ending** with the stacks' table full, marks full, and giver, taker and destination over their limit.
- **Two jobs** with the same goods, giver and taker, one done and one lapsed, a part stolen in between.
- **One job and two takers** on one tick, in both orders: persons, players, and one of each.
- **Marks at full tables:** a job's two rows of money with the room for marks used up, at writing, a join, a load and
  each ending. A deal, a payment and a fetch out of a closed holder write no taking.
- **An outlay** of ten for goods that cost six: the trader has six of their own, the job four, and the giver those four
  at the end. The same with a lot changed in the content after the job was written.
- **A debt collected** in two parts by a job's taker: the creditor has all of it, the fee came once, with the second.
- **Due once:** a debt of each form over three cycles, by ticks, by hours and in one step, with a restart on the moment
  and one before and after it. The rows are the same.
- **A firm** whose keeper loses the post between the view and the deal, on the tick: `nothing`, and nothing moved. With
  no keeper over a restart: no deal, jobs paid, a lapsed fee in its chest with that full, debts due and late.
- **An allowance** over two traders and both ways of filling it, up to the last lot, over a restart at its moment.
- **A pair of runs,** one with the shelf emptied: only that one has a job, and its shelf is full again in time.
- **What a client gets:** the recorded messages of a session that opens nothing have no job, price or debt. In a pair of
  runs that differ in a trader's stock within one step, money, room or allowance, all messages up to the deal are the
  same.
- **Hunger:** a person and a character with the same numbers and goods have the same after ten days, and carry the same.
- **The scripted player** on the real server: takes a job, buys, hands in, sells, borrows and pays back, up to a set
  sum, with a rejoin and a restart on the way.

It is disproved if one of the two accounts is off by one, or if the test content's thirty days need a hand to keep a
shop going: then prices, allowances and jobs don't carry each other, and it is content's shape that is wrong and not its
numbers.

## Steps

Each is one merge that builds and passes, and brings its own part of the save.

1. **firms-and-posts:** the range, the rows, keepers, owners that are firms.
2. **deals:** offers, steps, the loader's proof, allowances, `buy` and `sell`, taken goods.
3. **debts:** the three forms, moments, late, lending, paying, savings, tabs, sales, the asks and names.
4. **jobs:** the entrusted mark, written to done for goods, every ending. Then debts, persons and things.
5. **needs-of-characters:** numbers, `use`, `room_percent`, the display. It needs only slices 3 and 4.
6. **trade-screens:** trade, accounts, a price for a topic.
7. **board-screens:** the board and what one has in hand.
8. **trade-measured:** the scripted player, thirty days of the test content, the measurements, the demo for the owner,
   the decisions to record.

## What it asks of others

- *Slice/word-of-mouth:* the mark of a taking names the giver where the goods were entrusted. An exchange by right is no
  taking. Its "no refusal comes from a mark" is said of *taken*, and so is the room for marks.
- *Slice/reasons:* the new asks, stops and names. The loader's sum of an envelope's names counts them.
- *Slice/use-and-ask:* the pages of a person's view, and what is in hand beside the notes.
- *Slice/goods:* a job as a kind of holder without a limit, a settlement of the rows with one mark, and `person_room` by
  hundredths for each person.
- *The milestone's page:* jobs are written where the money is and then hung; goods are fetched all at once; money for
  buying is set aside too; at the handing in nothing ends for want of goods.

## What could still go wrong

- *Money that runs dry or piles up.* Nothing here keeps a game's money going round. The long run shows it, and the
  private content's own runs.
- *The same person always first.* Whoever has the lower number gets the last loaf each time two stand there on one
  millisecond. If that shows in play the order can go by who came first, as the row knows since when they have been
  there.
- *Too many reasons at one hour,* when everything falls due on one evening. Turns bound it, and the walking may look
  like a crowd. That may be just right.
