-- Keeps everything it allocates: the soft limit must interrupt it, and the heap still over the
-- limit after a collection must get the VM thrown away.
-- expect: ui script: `ui`
local hoard = {}
local function ui(vm)
    while true do
        local block = {}
        for i = 1, 1000 do block[i] = i end
        table.insert(hoard, block)
    end
    return {tag = "window", title = "unreachable"}
end
return {ui = ui}
