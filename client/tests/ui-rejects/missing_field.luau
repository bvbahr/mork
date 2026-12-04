--!strict
-- Reads a field the view model does not have: it must not check.
local types = require("@mork/types")

local function ui(vm: types.ViewModel): types.Screen
    return {tag = "text", text = vm.health}
end

local script: types.Script = {ui = ui}
return script
