-- An onDrop that returns a 2^40-leaf DAG built around an intent: printed cut at its budget, and
-- not taken for an intent.
-- client flags: --drop a,b
-- expect: ...
local dag: any = {verb = "moveItem", from = {kind = "slot", container = "pockets", index = 0},
    to = {kind = "slot", container = "pockets", index = 1}}
for _ = 1, 40 do dag = {dag, dag} end
local function ui(vm)
    return {tag = "window", title = "drop", children = {
        {tag = "slot", id = "a", drag = "payload"},
        {tag = "slot", id = "b", onDrop = function(from) return dag end},
    }}
end
return {ui = ui}
