-- A tree of 2^40 leaves made of 40 tables: the build must stop at its node budget.
-- expect: cut
local dag: any = {tag = "text", text = "leaf"}
for _ = 1, 40 do dag = {tag = "row", children = {dag, dag}} end
return {ui = function(vm) return {tag = "window", title = "dag", children = {dag}} end}
