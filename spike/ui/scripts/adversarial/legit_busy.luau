-- A well-behaved UI that spends a few ms per frame in script. Run it while the client is paused
-- from outside (SIGSTOP/SIGCONT, standing in for a descheduled or swapping client): the watchdog
-- measures wall time, so a pause that lands inside `ui` parks the UI until its file changes.
-- Well-behaved on the slowest host the suite runs on, under ASan, so a stop it gets can only be the
-- pause's. An unpaced headless client calls `ui` back to back, so the pauses still land inside it.
local function ui(vm)
    local total = 0
    for i = 0, 49999 do total += i end
    return {tag = "window", title = "busy", children = {{tag = "text", text = tostring(total)}}}
end
return {ui = ui}
