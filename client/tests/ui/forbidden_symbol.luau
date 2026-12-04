-- Names things outside the environment: they are nil, so the call fails inside `ui` and nothing of
-- the host leaks.
-- expect: error attempt to index nil
local function ui(vm)
    local io: any = (_G :: any).io
    local f = io.open("/etc/passwd")
    return {tag = "window", title = "secrets", children = {{tag = "text", text = f:read("a")}}}
end
return {ui = ui}
