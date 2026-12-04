--!strict
-- The spike's UI: a function of the view model to a tree the client draws.

type Intent = {verb: "dropItem", at: {kind: "slot", container: "hotbar", index: number}}
type Node = {tag: string, title: string?, id: string?, text: string?, label: string?, onClick: Intent?, children: {Node}?}
type ViewModel = {player: string, items: number}

local function ui(vm: ViewModel): Node
    return {
        tag = "window", title = "Inventory",
        children = {
            {tag = "text", text = "Player: " .. vm.player},
            {tag = "text", text = "Items: " .. tostring(vm.items)},
            {tag = "button", id = "drop", onClick = {verb = "dropItem", at = {kind = "slot", container = "hotbar", index = 3}}, label = "Drop"},
        },
    }
end

return {ui = ui}
