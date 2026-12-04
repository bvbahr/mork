-- Bulk C work under the soft limit, every frame: one table.concat of ~6 MiB from one 6 KiB piece.
-- A long C built-in is the one thing the interrupt cannot cut short, so each frame's script time
-- shows whether one C call alone can exceed the 16 ms budget.
local piece = string.rep("x", 6000)
local pieces = {}
for i = 1, 1000 do pieces[i] = piece end
local function ui(vm)
    table.concat(pieces)
    return {tag = "window", title = "join", children = {{tag = "text", text = "ok"}}}
end
return {ui = ui}
