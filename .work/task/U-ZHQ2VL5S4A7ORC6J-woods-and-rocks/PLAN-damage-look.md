# Plan: how damage looks, and who sees it

For the fix round after the owner's walk (STATE.md, Next 1), by D-W534LTJ5CJ2BDDWG. Built as it says here. It replaces the wire's plant part in DESIGN-obstacles.md (section 2, item 4) where the two differ.

## What is sent
- `Message::Cracks` gets one count byte after its origin: blocks in the low four bits, plants in the high four, 1 to 8 between them. The block runs stay as they are. Plants follow in runs of one column: its offset (2 bytes), then 1 byte a plant: cell 2 bits, stage 2, side 3, last of its run 1.
- No column version goes with it, against the design. A plant that has fallen is in the column's own mask, which decides what is drawn, and never stands again; a late word of it only waits out its time in the client's table.
- **The side** is one of 8, told in the plant's own turned frame, since the shapes are made for sides of that frame. Told as a compass point it would be rounded twice, and a bite could sit 45° off instead of 22.5° at most.
- **When the side moves:** the server adds up the blows by where they came from. The side is settled anew only when the stage grows. The shape changes then anyway; a bite that jumped round the trunk between two blows would look broken.
- Blocks and plants share the client's 64 places, by distance, and the 8 a message. So who joins later or walks up is told as everyone else is, within about a second.
- `BuildOutcome::Struck` carries the side beside the stage, so one's own blow shows without waiting for a turn. It goes into the same table; the client's own list of struck plants goes away.
- It also carries the low 27 bits of its blow's tick, which were spare in its word, and the table keeps the later of two words whichever comes first. The client reads them as the latest tick with those bits that is at most 32 past the newest it has heard, so that no answer can hold off what is said after it for more than about a second; one that could only be of before the server's first tick says nothing of the damage. Without it an answer that came late undid newer damage. Within one tick the word to all is the later, as it tells what the tick ended in.
- The decoder refuses a `Cracks` that names a block or plant twice, or that cuts one run in two: the encoder writes neither.

## What is saved
Nothing, as for blocks (D-WAOXUGTAMGD2HA2M). The server's table holds the sum and the side beside the damage, in its fixed places.

## Shapes: made at build time, not cut at a blow
The trial already cut its shapes beforehand, on the build machine. That stays: `tools/plants` makes every tree and rock at every stage and side, and the client only picks one.
- A blow costs no frame anything, so there is nothing to cut in one, and no code for cutting in the client.
- **The buffer** is one that never changes, filled at start: its size is fixed by the build. Ceiling: 8 MB, asserted by the generator; it is 4.8 MB, read in place. To stay under it, only what a cut touches is stored for each side; the rest of a tree (its crown) is stored once, vertices are packed to 24 bytes, and triangles share corners.
- **Chips** lie about the foot, so they have to follow the ground there. The core tells of each struck plant how the ground rises along x and along z.
- **Nothing can be full.** A client knows at most 64 struck plants (`CRACKS_SHOWN`) and has room to draw 64 and the one aimed at. If more are struck in sight, the server tells the nearest 64, and the others look unhurt until one walks nearer.
- *Turned down:* cutting in the client into a fixed buffer. It needs a second copy of the cutting in C, up to 170 KB a tree, a rule for a full buffer, and it falls in the frame of the blow, for many trees at once when a horde passes or one joins.

## The far form
A struck tree keeps its full shape at every distance. There are at most 64, so they cost at most some 80,000 triangles, and the bite neither vanishes nor jumps at 26 m. If the reference machine says that is too dear, a struck tree beyond 60 m is drawn unhurt instead.

## Boulders
The rock is drawn unchanged, and its cracks over it: thin strips made beforehand that lie on its faces, a draw of their own with a small shader. They grow out from where the blows land, branch, and never close a ring, which would read as a mosaic of plates. Of a rock of several stones the one that shows the most to the blows cracks first, and one more with each stage as long as another faces them. A strip is as wide as its crack or a pixel, whichever is more, and fades by as much as it was widened, so a far one goes pale and does not flicker.

*Turned down:* the rock's faces divided along the cracks. It stores every rock again for each stage and side, and its thin faces flicker from afar.

## The aim line
The plant once more, behind itself, a few pixels out to each side, in one pale colour. Only the aimed plant pays. Neither the plant nor its colour changes.

## Boulders and zombies
The large rocks' threshold goes from 9 to 10, an ordinary zombie's strength, which must be over it to do anything. A player's bare hands had that same strength, so theirs goes to 11, or nobody could break a boulder. Small rocks still break for zombies.

**For the owner:** a player on a boulder is then out of reach of ordinary zombies for as long as they like (H5 in DESIGN-obstacles.md). Stronger kinds, zombies climbing, or rocks too steep to stand on would answer it. Nothing here does.
