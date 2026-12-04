-- Asks for about 800 MB in one request, past the whole script block: no interrupt can stop a
-- single request, so the pool must refuse it and Luau's out-of-memory error unwind to the host.
-- expect: exhausted the
local function ui(vm)
    local big = string.rep("x", 800 * 1024 * 1024)
    return {tag = "window", title = "unreachable"}
end
return {ui = ui}
