-- Sorts a million slots alternating between two distinct strings that share a 1 MiB prefix, with the
-- default comparison: every comparison reads a megabyte in C. (Equal objects compare at once, and
-- string.rep results are interned, so the strings differ by their last byte.) It fits the pool.
-- Luau's own sort runs for many seconds on this; the environment's polls the interrupt between
-- comparisons, so the watchdog stops it. With MORK_UI_TEST_UNGUARDED_LIBRARY it hangs.
-- expect: `ui` was interrupted after
local function ui(vm)
    local prefix = string.rep("a", 1024 * 1024)
    local a, b = prefix .. "a", prefix .. "b"
    local slots = table.create(1000000)
    for i = 1, 1000000 do
        slots[i] = if i % 2 == 0 then a else b
    end
    table.sort(slots)
    return {tag = "window", title = "sorted", children = {{tag = "text", text = "done"}}}
end
return {ui = ui}
