-- Recurses without end: Luau's call depth limit must turn it into a plain error.
local function down(n: number): number
    return 1 + down(n)
end
local function ui(vm)
    down(0)
    return {tag = "window", title = "unreachable"}
end
return {ui = ui}
