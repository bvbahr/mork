-- A plain find whose needle nearly matches at every position of a long haystack. Luau's own find
-- tries each position with a memcmp that runs to the needle's last byte, for hours, in one C call
-- that no interrupt lands in. The environment's find searches with memmem, which is linear: the
-- frame is slow (tens of ms) but ends. With the test-only switch that leaves Luau's own find in
-- (MORK_UI_TEST_UNGUARDED_LIBRARY) this is the hang abandon.sh and tsan.sh use.
local function ui(vm)
    local haystack = string.rep("a", 16 * 1024 * 1024)
    local needle = string.rep("a", 4 * 1024 * 1024) .. "b"
    local found = string.find(haystack, needle, 1, true)
    return {tag = "window", title = "find", children = {{tag = "text", text = tostring(found)}}}
end
return {ui = ui}
