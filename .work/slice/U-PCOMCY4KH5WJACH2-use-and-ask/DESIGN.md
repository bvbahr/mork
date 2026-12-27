# Design: use-and-ask

A player points at somebody or something, sees what there is to see, and hears why. The milestone's DESIGN.md has the
shapes ("What a client is told", "What people know", "Nothing twice"). This page rests on slice/reasons
(U-PDWJPV73BZYDA6W5) for the why, on slice/word-of-mouth (U-CV3EBJ4RGD67UOMG) for words and marks, and on slice/goods
(U-C5XC7PZUHGLMREWF). None of them is built, and nothing here was run. Every figure is reckoned.

## The shape in short

1. **One thing is open at a time, and the server says what.** A client asks to open what it points at. Until the server
   grants it, the client has nothing about it, and it hears no more once it is shut.
2. **What is open is state and no event.** The whole view goes out again when it changes, and only the newest counts.
3. **What somebody says is made into words on the server.** The client gets finished text. So it can't tell a second
   text from a first, and content's lines for what hasn't happened stay where they are.
4. **Asking changes nobody.** An answer comes from the person's own why and words, by the rules others are told by, and
   leaves a note with the player.
5. **A thing's look is a block.** So everybody sees it by what the world's blocks have already.

## Pointing

The client walks its look as it does for a build (`core/src/build.rs#aim`), and also asks which told actors' bodies the
line meets before the block. The nearest is what is pointed at. A kind that `talks` and a block that `opens`, both in
the shared content, show that there is something to press. That is all a client knows by itself.

`Open` names an actor's slot and the tick it was drawn at, or a voxel. The sim answers on the tick it takes it:

| It asks | By |
|---|---|
| Is it there? | the slot has held the same actor since that tick, and it is a person; or a thing stands at the voxel |
| Is it in reach? | the player's reach from the eyes to the nearest point of the body or the voxel, by the server's places |
| Is it in sight? | a line from the player's eyes to the middle or the head of it, with no block between. Light doesn't matter, as one can feel for what is within reach |
| May they? | a thing that content calls `shut` opens for its owner and the roles it is `open` to, and for nobody else |

**Any no is the one refusal `nothing`,** also for a slot or a voxel that has nothing. The first three are asked again
every tick while it is open. When one fails the view ends, by the same word.

## What is open

A client's place in the sim has what is open, a number that rises with each change, and the last thing asked. A view is
one of three, each with fixed room:

| | Has | At most |
|---|---|---|
| **A person** | what they are called, whether the player knows their name, the last answer, and the topics one can ask | 8 topics |
| **A thing** | what it is called, its goods and one's own | 16 rows each, and how many more there are |
| **The notes** | a page of them, newest first | 8 notes |

A person's goods are never in it. The person's name is there once the player has heard it, which the notes say, or once
they have been asked for it.

**It is sent** when what it is made from has changed, by a digest taken every tick of the few rows it reads. The lane
gets one slot for it beside the chunk answers, which the sim fills anew as long as the task hasn't taken it. So a slow
link gets fewer views and never an old one last, and the sim never waits.

## Doing something

`Do` has a number that rises, the number of the view it was pressed in, and one of these:

| | Refused with a reason if |
|---|---|
| `take` an item, an amount, own or taken | there is less, one can't carry it, the table is full |
| `put` the same | the player has less, the thing is full |
| `ask` a topic | that topic isn't offered any more |
| `page` of the notes | |
| `name` oneself | see "A name" |

One is carried out a tick for each client, and the next waits in its ring as chunk asks do. If the view has changed
since in a row that this one touches, it is refused as `changed`, and the new view goes out. The answer is a field of
the view: the number, and done or a reason. Before anything else reach, sight and whether they may are asked for that
tick, and if one of them fails it is `nothing`, whatever was asked.

**Taking** is slice/word-of-mouth's: the exchange decides whether it is one, marks it, writes the deed and asks who saw
it. The view says whose a thing is only if content's text for it does. A baker's shelf says so, and a sack in a yard
doesn't.

**What a player knows of marks.** They hold no words. So goods are shown as taken, and by whose name if they have it, if
*their own character* is the doer of the mark's deed. All others with a mark are their own to them, and the server
adds them to the own ones before it sends anything. Paying goes by the same (slice 9).

## Asking

Topics are content's, up to 8, each with a key, the player's words for it, a rule whether this person offers it, and
what answers it:

| Answered by | What is said |
|---|---|
| `why` | the text of their why. Without one, content's line for a day like any other |
| `news` | the word they would tell this player: by `tells`, with the player as the listener, the largest that gives a line this player has no note of from them. Without one, content's line for nothing new |
| `text` | a line of content's for this topic, by role and person |

**The text of a why** is up to three, all from the reason:
- `text` needs nothing.
- `story` has places to fill from a deed, and is said if the person still has the word that asked, or one of the why's
  deed.
- `instead` is the second text. It is said to whom they don't trust, by content's rule `trusts`, which reads their
  regard for the player and their own numbers. Content's list of who may have one is short, and the loader refuses any
  other person's or role's.

**Places to fill** in a story or a line of news: `{doer}`, `{to}`, `{thing}`, `{item}`, `{amount}`, `{spot}`, `{ago}`,
`{witness}` and `{teller}`. Each comes from the *word* and from nothing else. Without a name `{doer}` is content's text
for the look, "somebody in a brown coat". The loader refuses a place that the deed's kind doesn't have. `{ago}` is one
of content's few spans, such as "this morning", so no figure gives away the millisecond.

A line has room for 200 bytes when it is filled in. The loader works out the longest each can get, by the longest name,
look and spot, and refuses more.

**What the player says of themselves:** a person who knows the player by sight has a regard, and `to.*` in `tells` and
`trusts` read it. Being asked doesn't make them know anybody. That would be a deed with `introduces`, and comes when
play asks for it.

## Speaking up

A reason can have an `aloud` line, without places to fill. Each tick a few persons are looked at in turn, so that
everybody is within half a second. One speaks if
- they have a body, their why's reason has a line, and it is `aloud_every_ms` since they last spoke
- a player is within content's `earshot_m`, and both are at one `indoors` spot or neither is at any
- and that player has room: no more than `lines_at_once` in the last `line_shown_ms`

Then every such player near enough gets it who has room, in the order of the distance if more speak in one tick. It
names the speaker as content calls them, "the baker", and goes out as a message of its own on the reliable stream. The
lane has a ring for `lines_at_once` of them, and one too many is dropped and counted.

When somebody last spoke is kept beside the society and not in the person's row. No rule reads it. So a day with a
player near is the same as one without, to the bit. It is saved, so that a restart doesn't let everybody speak anew.

## Notes

An answer becomes a note. What was overheard doesn't. A row, 48 bytes: the character, who said it, the line's key and up
to six numbers that fill its places, and when.
- **Names are kept as numbers into the world's own list of names,** where a name stays that a note uses. So it holds
  when that person is gone. The text is made when it is shown. If content words a line otherwise, old notes read
  otherwise too. A key that is gone from content is refused at load as any structural one.
- *The same line by the same person with the same numbers* gets the new time and is no second note.
- Each character has room for `notes_each`, 32 for the first game. The oldest goes first. A new character begins with
  none, and all go with their character.

## A name

A character has a name of 1 to 24 letters, marks, digits, spaces, `-` and `'`, with no space at either end and none
double. The server asks with a view of its own when a character without one plays, and a player can go about without
giving one: then they are "a stranger". It is given once. Two may have the same, as people do. The name goes to a client
only inside a line somebody says. Content's persons have theirs from content, and somebody new gets one from content's
list by the secret seed.

## A thing's look

A thing stands at a voxel, and content gives its kind up to 8 looks, each a block. Which one it has is in the thing's
row, and **the row is what counts.** Whenever the chunk is held, the block there is made the same, by the ordinary edit,
and when a chunk is read or generated, before anybody is answered. So it reaches everybody who sees it as each edit
does, nobody else hears of it, and far from all players only the row changes.

A step or a stop of an errand has `leaves`: a kind of thing at that spot, and the look it gets when the step comes, or
when it ends. Nobody can build at a thing's voxel. A build there is refused as a new `Denied`, which the client can
predict, as the block says that it `opens` or is `fixed`.

Slice 7 has things that are no single block. Then the look is a number that says more than a block, and the row stays.

## On the client

`UiViewModel` gets `open` (nothing, a person, a thing, the notes, the name), the last refusal, and the lines overheard
with when they end. All have fixed room, some 6 kB. The script gets them as tables of its own types, and new intents:
`take`, `put`, `ask`, `page`, `name`, `close`. A window for each is in the base game's Luau, and one node is new:
`entry`, a line of text that the host holds, with a most in bytes, which only `name` takes.

Whether a screen is open is the client's, as with the other panels (D-VZPQDJVWHHPG62Y5): it opens with the first view
after an `Open`, Escape shuts it at once, and a view that arrives after `Shut` is dropped by its number. While it is
open the mouse is the screen's and the walk's keys stay the player's. Walking off shuts it, since it is out of reach
then.

Text from the server is display text and nothing else: the host marks it as `Text`, and refuses control characters and
bytes that aren't UTF-8 before a script sees them.

## On the wire

| Message | Way | Bytes at most |
|---|---|---|
| `Open`, `Shut`, `Do` | to the server, on the control stream | 40 |
| `View` | to the client, same stream | 2,400 |
| `Line` | to the client, same stream | 260 |

`View` and `Line` go before chunk answers and are charged to the pacer. The protocol's digest changes. A client that
sends a `Do` with nothing open, or an item content hasn't, gets `nothing`. Only what can't be read ends the session.

## Content

| Field | Where |
|---|---|
| a reason's `story`, `instead`, `aloud`; `topics`; a deed kind's line for `news`; what looks, spots, spans, roles and things are called | `society.json`, the server's alone |
| `trusts`, a topic's rule | rules there, in an envelope `Asked`: `person.numbers.*`, `to.regard`, `chance`; bool, and no if it fails |
| `aloud_every_ms`, `earshot_m`, `lines_at_once`, `line_shown_ms` | `society.json` |
| `notes_each` | `server.json` |
| a thing's `looks`, `shut`; a step's `leaves` | `society.json` |
| a kind's `talks`, a block's `opens` and `fixed` | shared content |
| the words on the screens' buttons and refusals | the client's translations, as today |

What people say is in the one language the server's content is written in.

## What it costs

| | Reckoned |
|---|---|
| Notes, 256 characters × 32 × 48 bytes | 393 kB in the image. It is the largest table so far |
| An open view: reach, two lines of sight, a digest | 2 µs a tick for each player |
| Filling in a view with 32 rows or a line | under 10 µs, when something changed |
| Speaking up: 64 persons in 10 ticks, against 8 players | under 1 µs a tick |
| `news`: up to 32 rules, and a look at 32 notes for each | 15 µs, one a tick for each player at most |

No heap, as everything has its room from the start.

## What else was weighed

| Way | Why it lost |
|---|---|
| Lines in the shared content, and a key on the wire | a changed client reads every line there is, and sees that a person used the second one |
| A view as a stream of changes | smaller, and one lost order leaves a wrong screen that nobody notices |
| Views as datagrams | a view of 2 kB takes two, and it must not be lost |
| What is near goes out with the actors, for a quick screen | then a changed client looks into every pocket |
| Different refusals for shut, dark and not there | whoever walks along a wall would learn where the chests are |
| Notes that hold their text | 200 bytes each, 1.6 MB, copied with every cut |
| A look as an actor's record | things would take places in the told set |
| Asking makes the person know the player | whoever asks around would be known to all for it, before they did anything |

## Tests, and what would disprove it

| Test | Disproved by |
|---|---|
| Open a person and a chest at the reach, a finger past it, behind a wall, through a window, with the slot given to another meanwhile | a view where there should be none, or none where there should |
| All bytes sent to a client that has opened nothing, beside one that has, in a village where goods, words and regards change all day | a byte that differs, but for lines overheard and what is seen of bodies and blocks |
| Shut, too far, behind a wall, nothing there, no such slot: asked a thousand times each | an answer, or its length, that differs |
| A load that doesn't come: the why, by the one it happened to; the same by another who was told. Then with the word forgotten | another text than the test lists, a name that isn't in the word |
| A person with a second text, before one they trust, one they don't, and a stranger. The bytes of both | the wrong one, anything on the wire that says which it is |
| Everybody asked everything each hour of thirty days, each answer held against the person's own why and words | a place filled with something that isn't in them, but for the second texts |
| Ten lines due in one place with two players near and one out of earshot, one indoors; over a day; over a restart | more than allowed, one too early, different lines for the two, one through a wall |
| The same run with a player who stands about, asks and overhears, and without | a bit of the society that differs |
| Notes: told twice alike, told differently by two, one too many; then a rejoin, a restart, the end of who told it, the deed gone; a new character | another list than the test's own |
| Two players take the last loaf in one tick; one presses on a view that is out of date; a `Do` sent twice | two loaves, goods for a view that no longer held, a second taking for one number |
| Goods a player was given that somebody else took; ones they took themselves | the first shown as taken, the second not |
| A look changed far from everybody, near somebody, while the chunk is just being read, before a restart and between the row and the block | a block that isn't the row's look when a client has the chunk; a player's build in that voxel |
| Names: every length and each kind of letter, bytes that aren't text, a control character, one with places to fill in it | one that gets through, a name that is filled in a second time |
| The longest line with the longest name; every screen at its fullest under the script's budget | text cut off, a node refused |

**Planted faults:** the refusal says `shut`; a view sent once more after it is shut; the story filled from the deed's
row; the news weighed for another person's regard; what was overheard noted; a mark shown to whoever holds the goods;
the look written to the block and not to the row.

## Steps

1. **open-and-shut:** pointing, `Open`, the view's slot, a thing's goods, `take` and `put`, the refusals, with the
   screen. After slice/goods and slice/word-of-mouth's marks.
2. **looks-as-blocks:** a thing at a voxel, its look, `leaves`. Beside 1.
3. **ask-why:** the person's view, topics, lines filled in on the server, the second text. After slice/reasons.
4. **notes-and-names:** the notes, a character's name, `entry`. After 3.
5. **news-and-aloud:** `news`, after slice/word-of-mouth's telling, and speaking up.
6. **rung-2:** the test content's village on the demo server, for the owner to see.

## What it asks of others

- *The world's side* (mork-core): edits by the sim for a thing's look, before a chunk is answered. A voxel nobody can
  build at.
- *The client's side:* one more panel, `entry`, and a line against told actors' bodies.
- *The milestone's page:* a note has the line's key and numbers, and not the text.

## What could still go wrong

- *A crowd at a door.* A body in front takes the look. Pressing again after a step aside is what one does.
- *The same answers all day.* A person has one why and a few words. How soon that wears thin only play shows.
- *The notes' size.* If the image's cut gets too slow, characters that are away can keep theirs in a file of their own.
