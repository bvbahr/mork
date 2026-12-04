-- A button that asks for a verb the client does not know: a bad node, never a press of nothing.
-- expect: bad onClick is
local function ui(vm)
    return {tag = "window", title = "intent", children = {{tag = "button", id = "x", label = "X", onClick = {verb = "teleport"}}}}
end
return {ui = ui}
