--!strict
local types = require("@mork/types")

-- A single node must not pass as an empty list of windows.
local function ui(vm: types.ViewModel): types.Screen
    return {tag = "window", title = "connecting"}
end

return ui
