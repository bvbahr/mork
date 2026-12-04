--!strict
-- The spike's UI: a function of the view model to a tree the client draws.

local types = require("@mork/types")
type Intent = types.Intent
type Node = types.Node
type ViewModel = types.ViewModel

local function dropFromHotbar(index: number): Intent
    return {verb = "dropItem", at = {kind = "slot", container = "hotbar", index = index}}
end

local function ui(vm: ViewModel): Node
    return {
        tag = "window", title = "Inventory",
        children = {
            {tag = "text", text = "Player: " .. vm.player},
            {tag = "text", text = "Items: " .. tostring(vm.items)},
            {tag = "button", id = "drop", onClick = dropFromHotbar(3), label = "Drop"},
        },
    }
end

local script: types.Script = {ui = ui}
return script
