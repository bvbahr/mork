-- Nests windows far past the walker's depth limit: the walk must stop at the limit with a bad
-- node, and the C stack must not follow the tree down.
local function ui(vm)
    local tree: any = {tag = "text", text = "the bottom"}
    for depth = 0, 4999 do
        tree = {tag = "window", title = "depth " .. depth, children = {tree}}
    end
    return tree
end
return {ui = ui}
