-- Never returns from `ui`: its CPU budget must stop it within a window of frames.
-- expect: error `ui` was interrupted after
local function ui(vm)
    while true do end
    return {tag = "window", title = "unreachable"}
end
return {ui = ui}
