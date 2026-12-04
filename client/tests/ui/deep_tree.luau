-- Nests rows far past the depth limit: the build must stop there with a bad node, and the C stack
-- must not follow the tree down.
-- expect: bad nested too deep
local tree: any = {tag = "text", text = "the bottom"}
for _ = 1, 500 do
    tree = {tag = "row", children = {tree}}
end
return {ui = function(vm) return {tag = "window", title = "deep", children = {tree}} end}
