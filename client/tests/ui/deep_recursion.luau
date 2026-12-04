-- Recurses without end: the growing stack must end in a plain error, the script's heap refusing
-- it before Luau's own depth limit is reached, and never in a crash.
-- expect: error `ui` ran out of the
local function down(n: number): number
    return 1 + down(n)
end
local function ui(vm)
    down(0)
    return {tag = "window", title = "unreachable"}
end
return {ui = ui}
