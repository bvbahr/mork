--!strict
-- A script that declares a view model of its own, with a field of a type the client does not give:
-- it must not check, as the client passes the shape of ui/types.luau.
local types = require("@mork/types")

type ViewModel = {health: string}

local function ui(vm: ViewModel): types.Node
    return {tag = "text", text = vm.health}
end

local script: types.Script = {ui = ui}
return script
