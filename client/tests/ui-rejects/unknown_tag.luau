--!strict
-- A node of a kind the client does not draw: it must not check.
local types = require("@mork/types")

local function ui(vm: types.ViewModel): types.Node
    return {tag = "window", title = vm.address, children = {{tag = "slider", id = "x"}}}
end

local script: types.Script = {ui = ui}
return script
