-- Keeps more after its load than ui.json lets a script keep: stopped, though its heap holds it.
-- expect: error keeps
local hold = {}
for i = 1, 30000 do hold[i] = {i} end
return {ui = function(vm) return {tag = "window", title = "held " .. #hold} end}
