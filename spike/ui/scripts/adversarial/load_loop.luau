-- Never finishes loading: the load budget must stop the top level, not just `ui`.
-- expect: loading was interrupted after
local n = 0
while true do n += 1 end
return {ui = function(vm) return {tag = "window", title = "unreachable"} end}
