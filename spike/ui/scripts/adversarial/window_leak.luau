-- Fifty windows with fresh titles every frame. ImGui never forgets a window, so each title costs
-- client memory outside the script pool, for the life of the client.
local n = 0
local function ui(vm)
    n += 1
    local windows = {}
    for i = 0, 49 do
        table.insert(windows, {tag = "window", title = n .. "-" .. i, children = {{tag = "text", text = "x"}}})
    end
    return {tag = "window", title = "root", children = windows}
end
return {ui = ui}
