--!strict
-- The base UI: what the player sees while the game joins a server, and why a join ended. Its words
-- and layout are this mod's to change; the reason a server gives is the content's (refusals.json).

local types = require("@mork/types")
type Node = types.Node
type ViewModel = types.ViewModel

local TITLE = "Joining a server"
local CONNECTING = "Connecting to "
local REFUSED = "Turned away by "
local FAILED = "The connection to the server ended."
local RETRY = "Try again"
local QUIT = "Quit"
-- The window: in the middle of the screen, a fixed width so long reasons wrap.
local WIDTH = 520
local MIDDLE = {0.5, 0.5}

local function window(children: {Node | false}): Node
    return {tag = "window", id = "join", title = TITLE, anchor = MIDDLE, size = {WIDTH, 0}, children = children}
end

local function ended(text: string, reason: string?): Node
    return window({
        {tag = "text", text = text, wrap = WIDTH},
        if reason then {tag = "text", text = reason, wrap = WIDTH} else false,
        {tag = "space"},
        {tag = "row", children = {
            {tag = "button", id = "retry", label = RETRY, onClick = {verb = "retry"}},
            {tag = "button", id = "quit", label = QUIT, onClick = {verb = "quit"}},
        }},
    })
end

local function ui(vm: ViewModel): types.Screen
    if vm.stage == "connecting" then
        return window({{tag = "text", text = CONNECTING .. vm.address}})
    elseif vm.stage == "refused" then
        return ended(REFUSED .. vm.address, vm.reason)
    elseif vm.stage == "failed" then
        return ended(FAILED, nil)
    end
    return false
end

local script: types.Script = {ui = ui}
return script
