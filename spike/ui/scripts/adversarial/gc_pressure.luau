-- Holds many small live objects just under the soft limit and does almost nothing per frame: the
-- forced full collection at every frame's end re-marks all of them, every frame, unwatched.
-- client flags: --seconds 1
local hold = {}
for i = 1, 75000 do hold[i] = {i} end
local function ui(vm)
    return {tag = "window", title = "gc", children = {{tag = "text", text = tostring(#hold)}}}
end
return {ui = ui}
