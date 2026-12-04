-- Never finishes loading: the load budget must stop the top level, not only `ui`.
-- expect: error loading was interrupted after
local n = 0
while true do n += 1 end
return {ui = function(vm) return {tag = "window", title = "unreachable"} end}
