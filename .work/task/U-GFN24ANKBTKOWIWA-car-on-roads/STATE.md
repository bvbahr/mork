---
phase: finalize
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - The car's climb is measured on smooth slopes about each road's limit, and its ride and its hold in a bend at each road's speed, on roads the layout itself made
  - The map's slopes and speeds are kept or changed by that, in slice/faceted-ground's DESIGN-map.md
---

# task/car-on-roads

## Purpose
Find out whether the map's roads can be driven as they are meant to be, before a generator is built to them and the owner judges them.

## Scope
In:
- the spike's car, unchanged, on smooth slopes and on roads of the map trial, at the speeds the roads are meant for
- a proposal for each slope or speed that does not hold

Out:
- the engine decision, prediction over the network, a car a player can drive: milestone/vehicles
- roads inside places, where they meet at angles (B-GACNBKTOZVA42XTA), and bridges (B-7NQB3JLI2CJRU22F)
- anything merged to main: the drive is a trial

## Context & constraints
- The layout's roads climb 9, 14 and 22 % and are meant for 20, 15 and 10 m/s (asphalt, gravel, dirt; slice/faceted-ground, DESIGN-map.md, "Roads"). The car was measured on rough ground only and never at 20 m/s, so those numbers rest on road guides and on a model of one sprung mass.
- Both halves stand on task/map-walk (178e0a44e): the car in `core/examples/look_drive`, the map's roads in `core/src/world/map` and `core/src/look_map.rs`.
- This does not wait for the body's box (slice/faceted-ground, PLAN.md, point 1): it is the milestone's own measurement, and a car needs no box.
- The car's grip is a guess for dry firm earth, the same on every ground.

**Bounds, set before any drive (2026-12-24).** A road's numbers are wrong where one is missed:
1. *Slope:* on a smooth slope at a kind's limit, and at 1 % more as the inner edge of a bend has, the car comes in at the road's speed and still goes at least nine tenths of it after 200 m; and from a stand it gets there.
2. *Ride:* no road as a whole shakes the seat by more than 0.30 g RMS at its speed. That is the spike's own bound, what drivers bear for minutes on end.
3. *Hold:* all four wheels stay on the tread the whole way, both ways along the road, and no wheel is off the ground for more than 0.3 s.
4. *Room:* the hull strikes neither ground nor a tunnel's walls.

## Next
Nothing: it closes with this record.

## Evidence
- Criterion 1, branch trial/car-on-roads at 5c8fd5f15 (never merged; `core/examples/look_roads`, its `main.rs` names every command, `results.tsv` has every drive): 102 drives over 51 roads of three seeds, no bound missed. Worst shake 0.095 g of 0.30, no wheel in the air, no strike, the smallest measured wheel clearance 0.91 m, on dirt. Smooth slopes: at each limit and 1 % more the car holds its full speed after 200 m, and from a stand it reaches nine tenths of it within 105 m; nine tenths hold up to 18, 26 and 43 %. The pull agrees with the hand calculation within 0.5 %.
- The drives can fail: a node raised by 0.5 m gives 0.424 g, 1.33 s in the air and a strike; a bend of 40 m at 20 m/s throws the car off. The ground they ran on is the map's own at 204,000 random points. Every drive repeats bit for bit.
- Criterion 2: slopes and speeds are kept, in DESIGN-map.md, "Roads" and "Driven by a car".
- Reviewed by astra (shelf `briefs/looks-car-on-roads-review-result.md`): holds with changes, all taken. 20 m/s is a speed that was tried and no ceiling, the cause of the largest sideways push is a guess, and what was not driven is listed.

## Harvest
- [x] backlog: roads that change their slope inside a bend push a car sideways → B-WTM47TFCAMOT3VZK
- [x] perf: nothing in the product changes; the drives ran on a trial's branch
