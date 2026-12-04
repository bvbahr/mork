-- A tree of ~100 tables that shares its subtrees: 8 children per level, 10 levels, so the walker
-- visits 8^10 (about a billion) nodes. The script returns in microseconds; the walk is not watched.
local node: any = {tag = "text", text = "leaf"}
for level = 0, 9 do
    node = {tag = "window", title = "level " .. level, children = {node, node, node, node, node, node, node, node}}
end
return {ui = function(vm) return node end}
