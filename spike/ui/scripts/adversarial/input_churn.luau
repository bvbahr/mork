-- Inputs that come and go every frame under new ids, beside one the player types into: the texts
-- of those gone are let go for the new ones, and the typed text stays with its own input.
-- client flags: --type kept,typed
local frame = 0

local function ui(vm)
    frame += 1
    local children: {any} = {{tag = "input", id = "kept", hint = "typed into", onChange = function(text) end}}
    for i = 0, 2 do
        table.insert(children, {tag = "input", id = "churn" .. frame .. "-" .. i, hint = "comes and goes"})
    end
    return {tag = "window", title = "inputs", id = "inputs", children = children}
end
return {ui = ui}
