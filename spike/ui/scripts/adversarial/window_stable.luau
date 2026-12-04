-- Control for window_leak: the same fifty windows every frame.
local function ui(vm)
    local windows = {}
    for i = 0, 49 do
        table.insert(windows, {tag = "window", title = "w-" .. i, children = {{tag = "text", text = "x"}}})
    end
    return {tag = "window", title = "root", children = windows}
end
return {ui = ui}
