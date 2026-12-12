--!strict
local types = require("@mork/types")

local line: types.Node = {tag = "text", text = "retry" .. 3}
return line
