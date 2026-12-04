-- A plain find whose needle nearly matches at every position of a long haystack, the worst case for
-- a naive search. Luau's interrupt fires only in bytecode, so one C call runs to its end; here the
-- search is linear and the pool bounds the haystack, so the frame is slow (tens of ms) but ends.
local function ui(vm)
    local haystack = string.rep("a", 16 * 1024 * 1024)
    local needle = string.rep("a", 4 * 1024 * 1024) .. "b"
    local found = string.find(haystack, needle, 1, true)
    return {tag = "window", title = "find", children = {{tag = "text", text = tostring(found)}}}
end
return {ui = ui}
