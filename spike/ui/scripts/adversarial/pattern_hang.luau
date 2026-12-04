-- A pattern that backtracks for a very long time: eight runs of a repeated character in a row,
-- then a character the text lacks, so every split of the text is tried. (In a Lua pattern a `*`
-- repeats only a single character, not a group.) Luau's matcher calls the interrupt at every step,
-- so the watchdog stops it; Janet has no patterns to test.
-- expect: `ui` was interrupted after
local function ui(vm)
    local s = string.rep("a", 60)
    local found = string.find(s, "a*a*a*a*a*a*a*a*b")
    return {tag = "window", title = "hang", children = {{tag = "text", text = tostring(found)}}}
end
return {ui = ui}
