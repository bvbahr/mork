-- Raises a small DAG: the host formats the error value for its error line, in C.
local a: any = {1}
for _ = 1, 40 do a = {a, a} end
return {ui = function(vm) error(a) end}
