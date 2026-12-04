-- A well-formed intent for places the model has no slot for: printed, then refused by the model,
-- never written past its arrays.
-- client flags: --drop a,b
-- expect: the model refused an intent
local function ui(vm)
    return {tag = "window", title = "drop", children = {
        {tag = "slot", id = "a", drag = {kind = "slot", container = "hotbar", index = 39}},
        {tag = "slot", id = "b", onDrop = function(from)
            return {verb = "moveItem", from = from, to = {kind = "slot", container = "hotbar", index = 39}}
        end},
    }}
end
return {ui = ui}
