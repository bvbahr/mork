--!strict
local types = require("@mork/types")

local function message(value: string): string
    return value
end

local line: types.Node = {tag = "text", text = message("Joining a server")}
return line
