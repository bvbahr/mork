-- Live well under the soft limit, but live plus one frame of garbage crosses it, so every frame is
-- interrupted and fails.
-- client flags: --seconds 1
local hold = {}
for i = 1, 40000 do hold[i] = {i} end
local function ui(vm)
    for i = 1, 600000 do local garbage = {i} end
    return {tag = "window", title = "flap", children = {{tag = "text", text = tostring(#hold)}}}
end
return {ui = ui}
