-- A pattern that backtracks without end inside a C built-in: Luau's interrupt fires only in
-- bytecode, so only taking string.find's patterns away can stop this. string.find is plain-only,
-- so this finds nothing and returns at once.
local function ui(vm)
    local s = string.rep("a", 40) .. "b"
    local found = string.find(s, "(a*)*(a*)*(a*)*(a*)*c")
    return {tag = "window", title = "hang", children = {{tag = "text", text = tostring(found)}}}
end
return {ui = ui}
