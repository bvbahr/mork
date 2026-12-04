-- Sorts many equal strings, each its own copy, with the default comparison, which is a C call per
-- comparison. The sort is bounded by the pool, so this ends in milliseconds, with or without the
-- watchdog; it stays to hold the polling wrapper of table.sort to that.
local names = {}
for i = 1, 150000 do
    names[i] = string.rep("a", 120)
end

local function ui(vm)
    local sorted = table.clone(names)
    table.sort(sorted)
    return {tag = "window", title = "sorted", children = {{tag = "text", text = string.sub(sorted[1], 1, 8)}}}
end
return {ui = ui}
