--!strict
-- A script that reads the view model's health as text, which is a number: it must not check.
local types = require("@mork/types")

local function ui(vm: types.ViewModel): types.Node
    return {tag = "text", text = vm.health}
end

local script: types.Script = {ui = ui}
return script
