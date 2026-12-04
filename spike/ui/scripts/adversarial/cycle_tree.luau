-- A tree that contains itself: the walker must stop at its depth limit and report bad nodes, not
-- loop.
local root: any = {tag = "window", title = "cycle"}
root.children = {root, {tag = "text", text = "after the cycle"}}
return {ui = function(vm) return root end}
