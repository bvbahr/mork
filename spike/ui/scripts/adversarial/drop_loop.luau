-- An onDrop that never returns: it runs inside the budgeted frame, so the interrupt stops it, and
-- the message names the drop rather than `ui`.
-- client flags: --drop a,b
-- expect: :onDrop was interrupted after
local function ui(vm)
    return {tag = "window", title = "drop", children = {
        {tag = "slot", id = "a", drag = "payload"},
        {tag = "slot", id = "b", onDrop = function(x) while true do end end},
    }}
end
return {ui = ui}
