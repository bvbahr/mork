-- Keeps everything it allocates: the script's heap must refuse it, and the out-of-memory error
-- unwind to the host, which stops the script.
-- expect: error `ui` ran out of the
local hoard = {}
local function ui(vm)
    while true do
        local block = {}
        for i = 1, 1000 do block[i] = i end
        hoard[#hoard + 1] = block
    end
    return {tag = "window", title = "unreachable"}
end
return {ui = ui}
