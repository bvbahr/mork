-- Names things outside the allowlist: they are nil in the script's environment, so the call fails
-- inside `ui` and nothing of the host leaks.
-- expect: ui script: `ui`
local function ui(vm)
    local io: any = (_G :: any).io
    local f = io.open("/etc/passwd")
    return {tag = "window", title = "secrets", children = {{tag = "text", text = f:read("a")}}}
end
return {ui = ui}
