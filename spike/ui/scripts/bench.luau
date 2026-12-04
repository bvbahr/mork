--!strict
-- About the size of a full inventory: 200 items, each a line of text and a button, rebuilt every
-- frame from the view model, for the first timing numbers. scripts/bench.janet does the same work
-- in the same places: the text is joined here, and each button has its own intent.
local itemCount = 200

local types = require("@mork/types")
type Intent = types.Intent
type Node = types.Node
type ViewModel = types.ViewModel

local function use(id: number): Intent
    return {verb = "useItem", at = {kind = "item", id = id}}
end

local function ui(vm: ViewModel): Node
    local children: {Node | false} = {}
    for i = 0, itemCount - 1 do
        table.insert(children, {tag = "text", text = "Item " .. i .. " x" .. (1 + i % 7)})
        table.insert(children, {tag = "button", id = "use-" .. i, onClick = use(i), label = "Use"})
    end
    return {tag = "window", title = "Bench " .. vm.player, children = children}
end

local script: types.Script = {ui = ui}
return script
