--!strict
-- The base UI: what the player sees while the game joins a server, why a join ended, why the game
-- did not start, when it did not, and the devtools panel while they play. The client's settings
-- already resolved the tools' and failures' text ids in the same language.

local types = require("@mork/types")
type Node = types.Node
type Text = types.Text
type ViewModel = types.ViewModel

-- The host passes the selected language once. Show a missing translation by its id.
local translations: types.Translations, patterns: types.Patterns = ...
local function words(id: string): Text
    return translations[id] or (id :: unknown) :: Text
end

-- The host splits at {} once. A missing translation has no parts: keep its id.
local function fill(pattern: Text, value: Text | number, other: (Text | number)?): Text
    local parts = patterns[pattern]
    if not parts or #parts ~= (if other then 3 else 2) then return pattern end
    local line = parts[1] .. ((value :: unknown) :: string | number) .. parts[2]
    if other then line ..= ((other :: unknown) :: string | number) .. parts[3] end
    return (line :: unknown) :: Text
end

local TITLE = words("mork.ui:joining")
local CONNECTING = words("mork.ui:connecting")
local DECLINED = words("mork.ui:declined")
local FAILED = words("mork.ui:failed")
local RETRY = words("mork.ui:retry")
local QUIT = words("mork.ui:quit")
local NEW_SERVER = words("mork.ui:new_server")
local TRUST_ADVICE = words("mork.ui:trust_advice")
local TRUST = words("mork.ui:trust")
local LEAVE = words("mork.ui:leave")
local CHANGED = words("mork.ui:changed")
local OFFERED = words("mork.ui:offered")
local TRUSTED = words("mork.ui:trusted")
-- Forgetting is a step of its own, away from the refusal, never the quick way past one.
local KNOWN_SERVER = words("mork.ui:known_server")
local CHANGED_ADVICE = words("mork.ui:changed_advice")
local UNTRUSTED = words("mork.ui:untrusted")
local TRUSTING = words("mork.ui:trusting")
local FORGET_ADVICE = words("mork.ui:forget_advice")
local FORGET = words("mork.ui:forget")
local BACK = words("mork.ui:back")
local FORGETTING = words("mork.ui:forgetting")
local FORGOTTEN = words("mork.ui:forgotten")
local KNOWN_SERVERS_UNUSABLE = words("mork.ui:known_servers_unusable")
local KNOWN_SERVERS_ADVICE = words("mork.ui:known_servers_advice")
local CACHE_UNUSABLE = words("mork.ui:cache_unusable")
local REPLACED = words("mork.ui:replaced")
local OTHER_CONTENT = words("mork.ui:other_content")
local NOT_STARTED = words("mork.ui:not_started")
local PLAYER_FOLDER = words("mork.ui:player_folder")
local START_RESULT = words("mork.ui:start_result")
-- The window: in the middle of the screen, a fixed width so long reasons wrap, within the window's
-- padding on either side.
local WIDTH = 520
local PADDING = 8
local MIDDLE = {0.5, 0.5}
-- The devtools panel, in the top right corner, out of the way of the world's middle and of the
-- debug text down the left; under each tool the server does not let the player use, why not.
local DEVTOOLS = words("mork.ui:devtools")
local TOOL_LABEL = words("mork.ui:tool_label")
local CORNER = {1, 0}
local INSET = {-16, 16}
local DENIALS: {[types.Denial]: Text} = {
    ["not-granted"] = words("mork.ui:not_granted"),
    ["kind-cannot"] = words("mork.ui:kind_cannot"),
}

-- What the player is told for a while after a join that sees less far than they asked, by what kept
-- it so: at the top of the screen, out of the middle they play in.
local VIEW_TITLE = words("mork.ui:view_title")
local VIEW_CAUSES: {[types.ViewCause]: Text} = {
    server = words("mork.ui:view_server"),
    memory = words("mork.ui:view_memory"),
    gpu = words("mork.ui:view_gpu"),
}
local TOP = {0.5, 0}
local BELOW_TOP = {0, 16}

-- Every screen is the one window, so a screen that follows another stands where it stood.
local function titled(title: Text, children: {Node | false}): Node
    return {tag = "window", id = "join", title = title, anchor = MIDDLE, size = {WIDTH, 0}, children = children}
end

local function window(children: {Node | false}): Node
    return titled(TITLE, children)
end

local function text(line: Text): Node
    return {tag = "text", text = line, wrap = WIDTH - 2 * PADDING}
end

local function button(id: string, label: Text, intent: types.Intent): Node
    return {tag = "button", id = id, label = label, onClick = intent}
end

local SPACE: Node = {tag = "space"}

local function row(first: Node, second: Node, third: Node?): Node
    return {tag = "row", children = {first, second, third or false}}
end

local RETRY_BUTTON = button("retry", RETRY, {verb = "retry"})
local QUIT_BUTTON = button("quit", QUIT, {verb = "quit"})

-- A screen the join ended at, which offers to try again or quit, and then whatever `more` offers,
-- so that those two stand where they do on every such screen; up to six lines say why. The script
-- has no table library to join lists with.
local function ended(lines: {Node | false}, more: Node?): Node
    return window({
        lines[1] or false, lines[2] or false, lines[3] or false, lines[4] or false, lines[5] or false,
        lines[6] or false,
        SPACE,
        row(RETRY_BUTTON, QUIT_BUTTON, more),
    })
end

-- A tool's toggle, with its key beside its words, pressed off when the server does not let the
-- player use it.
local function toggle(tool: types.Tool): Node
    return {
        tag = "toggle", id = tool.id, label = fill(TOOL_LABEL, tool.key, tool.words), on = tool.on,
        onClick = {verb = "tool", tool = tool.id}, disabled = not tool.usable,
    }
end

-- Each tool, in content's order, and under it why it is denied, if it is.
local function devtools(panel: types.Devtools): Node
    local children: {Node | false} = {}
    for i, tool in panel.tools do
        children[2 * i - 1] = toggle(tool)
        children[2 * i] = if tool.denied then text(DENIALS[tool.denied]) else false
    end
    return {tag = "window", id = "devtools", title = DEVTOOLS, anchor = CORNER, offset = INSET, children = children}
end

local function shortened(notice: types.ViewNotice): Node
    local line = fill(VIEW_CAUSES[notice.cause], notice.horizontal, notice.vertical)
    return {tag = "window", id = "view-notice", title = VIEW_TITLE, anchor = TOP, offset = BELOW_TOP,
        size = {WIDTH, 0}, children = {text(line)}}
end

local function ui(vm: ViewModel): types.Screen
    -- The game did not start, so it joins no server, and the player can only quit.
    if vm.stage == "not-started" then
        return titled(NOT_STARTED, {
            if vm.startReason then text(vm.startReason) else false,
            if vm.playerFolder then text(PLAYER_FOLDER) else false,
            if vm.playerFolder then text(vm.playerFolder) else false,
            if vm.startResult then text(fill(START_RESULT, vm.startResult)) else false,
            SPACE, QUIT_BUTTON,
        })
    end
    local server = text(vm.address)
    if vm.stage == "connecting" then
        return window({{tag = "text", text = fill(CONNECTING, vm.address)}})
    elseif vm.stage == "declined" then
        return ended({text(fill(DECLINED, vm.address)), if vm.reason then text(vm.reason) else false})
    elseif vm.stage == "failed" then
        return ended({text(FAILED)})
    elseif vm.stage == "trust" then
        return window({
            server, text(NEW_SERVER), if vm.key then text(vm.key) else false,
            SPACE, text(TRUST_ADVICE),
            SPACE, row(button("trust", TRUST, {verb = "trust"}), button("leave", LEAVE, {verb = "leave"})),
        })
    elseif vm.stage == "changed" then
        return ended({
            server, text(CHANGED),
            if vm.key then text(fill(OFFERED, vm.key)) else false,
            if vm.pinned then text(fill(TRUSTED, vm.pinned)) else false,
            text(CHANGED_ADVICE),
        }, button("known-server", KNOWN_SERVER, {verb = "known-server"}))
    elseif vm.stage == "untrusted" then
        return ended({server, text(UNTRUSTED)})
    elseif vm.stage == "known-server" then
        return titled(KNOWN_SERVER, {
            server, text(TRUSTING), if vm.pinned then text(vm.pinned) else false,
            SPACE, text(FORGET_ADVICE),
            SPACE, row(button("forget", FORGET, {verb = "forget"}), button("back", BACK, {verb = "back"})),
        })
    elseif vm.stage == "forgetting" then
        return titled(KNOWN_SERVER, {server, text(FORGETTING)})
    elseif vm.stage == "forgotten" then
        return titled(KNOWN_SERVER, {server, text(FORGOTTEN), SPACE, row(RETRY_BUTTON, QUIT_BUTTON)})
    elseif vm.stage == "known-servers-unusable" then
        return ended({
            server, text(KNOWN_SERVERS_UNUSABLE), text(KNOWN_SERVERS_ADVICE),
            if vm.knownServers then text(vm.knownServers) else false,
        })
    elseif vm.stage == "cache-unusable" then
        return ended({server, text(CACHE_UNUSABLE)})
    -- A join that began cannot be tried again from these: the player quits.
    elseif vm.stage == "replaced" then
        return window({server, text(REPLACED), SPACE, QUIT_BUTTON})
    elseif vm.stage == "other-content" then
        return window({server, text(OTHER_CONTENT), SPACE, QUIT_BUTTON})
    elseif vm.viewNotice then
        -- The devtools panel first, so that it keeps its place among the windows as the notice goes.
        if vm.devtools then
            local windows: types.Windows = {devtools(vm.devtools), shortened(vm.viewNotice)}
            return windows
        end
        return shortened(vm.viewNotice)
    elseif vm.devtools then
        return devtools(vm.devtools)
    end
    return false
end

local script: types.Script = {ui = ui}
return script
