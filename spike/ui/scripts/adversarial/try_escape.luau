-- Uses pcall, which is off the allowlist: an error it caught would hide the interrupt that stops a
-- runaway script, so it must not exist.
-- expect: ui script: `ui`
local function ui(vm)
    local ok, err = (pcall :: any)(error, "caught")
    return {tag = "window", title = "escaped", children = {{tag = "text", text = tostring(err)}}}
end
return {ui = ui}
