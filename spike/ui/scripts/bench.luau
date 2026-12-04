--!strict
-- About the size of a full inventory: 200 items, each a line of text and a button, rebuilt every
-- frame from the view model, for the first timing numbers.
local itemCount = 200

type Place = {kind: "item", id: number}
type Intent = {verb: "useItem", at: Place}
type Node = {tag: string, title: string?, id: string?, text: string?, label: string?, onClick: Intent?, children: {Node}?}
type ViewModel = {player: string}

local function use(id: number): Intent
    return {verb = "useItem", at = {kind = "item", id = id}}
end

local function ui(vm: ViewModel): Node
    local children: {Node} = {}
    for i = 0, itemCount - 1 do
        table.insert(children, {tag = "text", text = "Item " .. i .. " x" .. (1 + i % 7)})
        table.insert(children, {tag = "button", id = "use-" .. i, onClick = use(i), label = "Use"})
    end
    return {tag = "window", title = "Bench " .. vm.player, children = children}
end

return {ui = ui}
