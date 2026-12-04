-- Keeps little, but makes about as much garbage each frame as it may keep: only what survives the
-- frame's collection counts, so it draws.
-- expect: list
local function ui(vm)
    local made = 0
    for _ = 1, 400 do
        local garbage = {}
        for i = 1, 128 do garbage[i] = i end
        made += #garbage
    end
    return {tag = "window", title = "flap", children = {{tag = "text", text = "made " .. made}}}
end
return {ui = ui}
