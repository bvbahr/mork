-- Reaches for pcall: an error it caught would hide the interrupt that stops a runaway script, so it
-- must not exist.
-- expect: error attempt to call a nil value
local function ui(vm)
    local ok, err = (pcall :: any)(function() end)
    return {tag = "window", title = "escaped"}
end
return {ui = ui}
