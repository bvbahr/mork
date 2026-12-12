--!strict
local types = require("@mork/types")

local function button(id: string, label: types.Text, intent: types.Intent): types.Node
    return {tag = "button", id = id, label = label, onClick = intent}
end

return button("retry", "retry", {verb = "retry"})
