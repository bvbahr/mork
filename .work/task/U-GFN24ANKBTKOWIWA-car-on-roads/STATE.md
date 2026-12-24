---
phase: execute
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
A coder drives it on `trial/car-on-roads`, stacked on task/map-walk (brief `briefs/looks-car-on-roads.md` on the shelf).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
