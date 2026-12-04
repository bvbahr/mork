-- Keeps little, but makes about as much garbage each frame as it may keep: only what survives the
-- frame's collection counts, so it draws. The garbage is a string doubled to 512 KiB, which costs
-- copies, not script time, so that the case tests memory and not the frame budget.
-- expect: list
local function ui(vm)
    local garbage = "x"
    for _ = 1, 19 do
        garbage = garbage .. garbage
    end
    return {tag = "window", title = "flap", children = {{tag = "text", text = "made " .. #garbage}}}
end
return {ui = ui}
