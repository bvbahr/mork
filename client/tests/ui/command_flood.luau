-- Rows side by side up to the node budget, most with children that are no list: each adds the
-- most commands a node can, its place in the row, its group, a note on its children and the
-- group's end. The list must hold them all, or cut itself short, and never write past its end.
-- expect: bad children is a list of nodes
local kids = {}
for i = 1, 624 do kids[i] = {tag = "row"} end
for i = 625, 1023 do kids[i] = {tag = "row", children = "x"} end
return {ui = function(vm) return {tag = "row", children = kids} end}
