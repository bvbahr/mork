-- A click intent that is a small DAG: the host prints it with a budget.
-- client flags: --click boom
local a: any = {verb = "none"}
for _ = 1, 40 do a = {a, a} end
local function ui(vm)
    return {tag = "window", title = "intent", children = {{tag = "button", id = "boom", onClick = a, label = "Boom"}}}
end
return {ui = ui}
