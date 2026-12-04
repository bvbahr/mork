-- Doubles a string past the whole heap in a few steps: the last is one request no interrupt can
-- stop, which the pool must refuse.
-- expect: error `ui` ran out of the
local function ui(vm)
    local s = "x"
    for _ = 1, 40 do s = s .. s end
    return {tag = "window", title = "unreachable " .. #s}
end
return {ui = ui}
