-- A click intent that is a DAG of 2^40 leaves and no verb: a bad node, never walked.
-- expect: bad onClick is
local a: any = {verb = {}}
for _ = 1, 40 do a = {a, a, verb = a} end
local function ui(vm)
    return {tag = "window", title = "intent", children = {{tag = "button", id = "boom", onClick = a, label = "Boom"}}}
end
return {ui = ui}
