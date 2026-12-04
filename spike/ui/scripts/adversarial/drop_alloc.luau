-- An onDrop that allocates without end: the pool or the CPU budget stops it, whichever comes
-- first, and either way the drop is named.
-- client flags: --drop a,b
-- expect: ui script: :onDrop
local function ui(vm)
    return {tag = "window", title = "drop", children = {
        {tag = "slot", id = "a", drag = "payload"},
        {tag = "slot", id = "b", onDrop = function(x)
            local hoard = {}
            while true do table.insert(hoard, {x, x, x, x, x, x, x, x}) end
        end},
    }}
end
return {ui = ui}
