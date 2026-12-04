-- A well-behaved UI that spends a little of its budget each frame: never interrupted.
-- expect: list
local function ui(vm)
    local total = 0
    for i = 0, 9999 do total += i end
    return {tag = "window", title = "busy", children = {{tag = "text", text = "total " .. total}}}
end
return {ui = ui}
