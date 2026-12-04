-- Fills the script's memory while it loads, before any frame: the host must stop it and reset the
-- VM, not abort on the refused allocation.
-- expect: loading exhausted the
local hoard = {}
while true do
    local block = {}
    for i = 1, 1000 do block[i] = i end
    table.insert(hoard, block)
end
return {ui = function(vm) return {tag = "window", title = "unreachable"} end}
