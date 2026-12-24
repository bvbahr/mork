---
created: 2026-12-25
---

# B-WTM47TFCAMOT3VZK Roads that change their slope inside a bend push a car sideways

## Why
On two asphalt roads of the map trial a car at 20 m/s is pushed sideways harder than their bends alone explain. On one the largest push over half a second was 0.60 g against 0.40 nearby on flat ground, on the other 0.51 against 0.42. With grip 0.5 the car left the second. The generator makes heights without looking at bends, so it will make such places too, and a player may leave the road there.

## Done-when
- It is known which mix of crest, dip and bend does it, by drives that take one away at a time
- The generator avoids it, or it is kept with the reason

## Notes
- For milestone/vehicles (U-PCVPSGR2BQ3ZLP6E), once there is a car a player drives: how much it matters depends on that car's grip and on wet roads, and neither is decided.
- Guesses not tried: a straight between two opposite bends, or no crest where one bend turns into the other.
- The drives: branch trial/car-on-roads at 5c8fd5f15, `core/examples/look_roads`, command `side`, and the last part of `results.tsv`. Roads 2 -3,2/-2,2 and 1618033988749 1,0/2,0.
