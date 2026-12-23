--!strict
-- A toggle that asks for a view setting the pane does not have: it must not check.
local types = require("@mork/types")

local function ui(vm: types.ViewModel): types.Node
    return {tag = "toggle", label = vm.address, onClick = {verb = "view_settings", setting = "shadows", choice = 1}}
end

local script: types.Script = {ui = ui}
return script
