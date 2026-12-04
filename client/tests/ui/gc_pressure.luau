-- Holds many small live objects under the limit on what it keeps, and does little each frame: the
-- full collection at each frame's end marks all of them, every frame, within the budget.
-- expect: list
local hold = {}
for i = 1, 5000 do hold[i] = {i} end
local function ui(vm)
    return {tag = "window", title = "gc", children = {{tag = "text", text = "holding " .. #hold}}}
end
return {ui = ui}
