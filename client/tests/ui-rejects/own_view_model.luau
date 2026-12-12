--!strict
-- Declares a view model of its own, with a field the client does not give: it must not check, as
-- the client passes the shape of content/ui/types.luau.
local types = require("@mork/types")

type ViewModel = {health: types.Text}

local function ui(vm: ViewModel): types.Screen
    return {tag = "text", text = vm.health}
end

local script: types.Script = {ui = ui}
return script
