-- A tree that holds itself: the build must stop at its depth limit, not loop.
-- expect: bad nested too deep
local row: any = {tag = "row"}
row.children = {row, {tag = "text", text = "after the cycle"}}
return {ui = function(vm) return {tag = "window", title = "cycle", children = {row}} end}
