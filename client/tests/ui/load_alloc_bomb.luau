-- Fills the script's heap while it loads, before any frame.
-- expect: error loading ran out of the
local hoard = {}
while true do
    local block = {}
    for i = 1, 1000 do block[i] = i end
    hoard[#hoard + 1] = block
end
return {ui = function(vm) return {tag = "window", title = "unreachable"} end}
