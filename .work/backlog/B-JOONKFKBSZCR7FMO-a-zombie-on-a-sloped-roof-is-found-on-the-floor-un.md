---
created: 2026-12-30
---

# B-JOONKFKBSZCR7FMO A zombie on a sloped roof is found on the floor under it by the routes

## Why
A zombie that routes and stands on a sloped roof over a loft would be taken for one on the floor below in 28 to 30 % of places, so it would plan its way from the wrong storey. On a slope the feet lie between two layers: `find_cell` (`server/src/nav/routes.rs`) looks for a cell at the layer of the feet, else the highest one below.

No zombie can meet it today. Navigation is refused on faceted ground (`server/src/server.rs`), the only ground with slopes to stand on, and the horde does not route (D-4CAVBY52XNUR55NB). So it belongs to whoever brings routes to faceted ground.

## Done-when
- A body whose feet lie between two layers on a slope is found on that slope, with a floor below it, tested over every place of a slant
- Routes on ground without shapes are as before, tested; if they do change, the siege's figures are measured again

## Notes
- The mend looked at was one layer up for feet between layers. Found with `task/roof-shape`, 2026-12-27.
