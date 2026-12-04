-- An onDrop that raises with a value too big to print: the error is reported within its budget,
-- and nothing is emitted.
-- client flags: --drop a,b
-- expect: :onDrop raised
local dag: any = {"x"}
for _ = 1, 40 do dag = {dag, dag} end
local function ui(vm)
    return {tag = "window", title = "drop", children = {
        {tag = "slot", id = "a", drag = "payload"},
        {tag = "slot", id = "b", onDrop = function(from) error({"refused", from, dag}) end},
    }}
end
return {ui = ui}
