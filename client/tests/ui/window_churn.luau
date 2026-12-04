-- Fresh window titles every frame. Dear ImGui never forgets a window, so the windows are keyed by
-- slot, not title, and its memory stays bounded.
-- expect: list
local n = 0
local function ui(vm)
    n += 1
    return {
        {tag = "window", title = "a" .. n, children = {{tag = "text", text = "x"}}},
        {tag = "window", title = "b" .. n, children = {{tag = "text", text = "y"}}},
    }
end
return {ui = ui}
