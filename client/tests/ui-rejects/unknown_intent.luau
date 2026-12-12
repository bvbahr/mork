--!strict
-- A button that asks for a verb the client does not know: it must not check.
local types = require("@mork/types")

local function ui(vm: types.ViewModel): types.Node
    return {tag = "button", id = "x", label = vm.address, onClick = {verb = "teleport"}}
end

local script: types.Script = {ui = ui}
return script
