# Carried: what is thought out for after the trial

**This is not reviewed as a whole.** Each landing step gets a short design and a review of its own just before it is built, and takes from here what still holds after the trial.

## Open points
- **The exact floor.** A slope's share loses three bits when it is packed, and a mix at a pixel can lie a little outside its ends. The floor has to hold after a share is unpacked and mixed.
- **The two dusks of the test day.** With a bearing by the hour, the sun stands on opposite sides at the two dusks. The test in `server/tests/night.rs` asks whether both halves look alike, but by colours and levels only. The bearing has to repeat with that day's halves, and the test has to ask for the direction too.
- **Twilight.** A straight line between phases does not by itself make a twilight without sun. Where the sun crosses the horizon follows from the two heights and has to be said.

## The sun's height
It is a value of the day's phases, beside the sky's level, and goes between phases as the level does. Hours of rise and set are worse: a second clock that has to be checked against the phases over the whole day, and that cannot describe a day with two dusks. Phases with the highest level have the sun over the horizon, those with the lowest at or under it, and a day of one level is not judged. The sim does not read it. If it ever does, the direction has to be worked out in whole numbers. A sun shadow later may move in steps of its own.

## States as content
- A state has three looks, for high sun, low sun and night, and a tone curve. It names no phase. States live in the shared time content with the name of the one shown, so that players on one server see the same and a server's mod can bring one. A mod adds one by an entry beside the others.
- Blending two states later is a mix of the numbers that the core hands to the client. Nothing is built for it.
- The server parses, checks and hashes this content. Its sim reads only a phase's level and floor, which stay.
- **What moves together:** the phases' colours leave and the sun's height comes in. The base and the test packs, the test day with two dusks, the checks, the digest and every reader of those colours change in one step. Content must come through the wire unchanged, and different versions must refuse each other cleanly. Old overlays and saves are not kept working.
- **Refused:** a channel under the floor in the shares without sky or in either sky light of any look, and a night over its ceiling. The floor is a bound in the core that no mod can lower.

## The shade's signal
- The never-darker check judges what D-YFHP4XFISQ2KNXGW says, unchanged. In check runs each pixel carries a second signal: whether its shade is under the floor on any channel. It is counted by itself, before edges and covered pixels are skipped, on coarse faces too.
- The test puts a shade under the floor where the drawn level is above the sim's. The never-darker check passes there, and the signal must fail.
- Floor, signal and the new shares land together, since today's shares break the floor.

## Other tests
- A sealed room lit by a torch, and a cave's mouth with a bright carried light.
- Opposite hues, and a carried light beside sky light.
- The actors' copy of the shade's formula against the core's.
- The haze's shares read from a picture of surfaces with known colour, not from a copy of the formula.
- The curve on coloured pixels and with other exponents. Tests that look for exact colours use a state whose curve does nothing.

## Facets
They bring more directions to the same table. How a facet names its direction is settled with its mesh format. It has to be told apart from slopes and from the flags of ladders.
