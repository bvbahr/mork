--!strict
-- The base UI: what the player sees while the game joins a server, why a join ended, why the game
-- did not start, when it did not, and the devtools panel while they play. Its words and layout are
-- this mod's to change; the tools' words are the client content's (client.devtools); the reason a
-- server gives is the content's (declines.json), as are the words for why the game did not start
-- (start_failures.json).

local types = require("@mork/types")
type Node = types.Node
type ViewModel = types.ViewModel

local TITLE = "Joining a server"
local CONNECTING = "Connecting to "
local DECLINED = "Turned away by "
local FAILED = "The connection to the server ended."
local RETRY = "Try again"
local QUIT = "Quit"
-- A server new to the player: what its key is for, and what trusting it commits them to.
local NEW_SERVER = "You have not played on this server before. It proves who it is with this key:"
local TRUST_ADVICE = "Trust it if this is the key its operator gave you. Once you do, the game "
    .. "refuses this address if its key ever changes."
local TRUST = "Trust and join"
local LEAVE = "Leave"
-- A key that is not the one the player trusted: refused, never asked about.
local CHANGED = "This server's key is not the one you trusted at its address. Another server may "
    .. "be posing as it, so the game did not join it."
local OFFERED = "Offered: "
local TRUSTED = "Trusted: "
-- What the player's known servers say of a server whose key changed: the button to it, and its
-- screen's title. Forgetting is a step of its own, away from the refusal, so that it is never the
-- quick way past one.
local KNOWN_SERVER = "Known server"
local CHANGED_ADVICE = "If its operator told you the key changed, forget the key you trusted under "
    .. KNOWN_SERVER .. ". The game then asks you about the new key."
local UNTRUSTED = "You did not trust this server's key, so the game did not join it."
local TRUSTING = "You trust this key at this address:"
local FORGET_ADVICE = "Forget it only on its operator's word that the server's key changed. The "
    .. "next time you join, the game asks whether you trust the key the server offers, as it did the "
    .. "first time."
local FORGET = "Forget this server"
local BACK = "Back"
local FORGETTING = "Forgetting the key you trusted at this address."
local FORGOTTEN = "You trust no key at this address now. When you try again, the game asks whether "
    .. "you trust the key the server offers: trust it only if it is the key its operator gave you."
-- The file of the servers the player trusts is damaged or out of reach: no server can be judged.
local KNOWN_SERVERS_UNUSABLE = "The game could not read or write the file of the servers you trust, so it "
    .. "cannot tell this server from one posing as it."
local KNOWN_SERVERS_ADVICE = "Repair the file, or remove it to trust each server afresh, then try again:"
-- The game's cache, where it keeps each server's content, is out of reach: the join cannot go on.
local CACHE_UNUSABLE = "The game could not use its cache folder to keep this server's content. Its "
    .. "output says which folder or file, and why; free some space or fix its permissions, then try again."
-- The game did not start: it says why in the content's words, which say what the player can do.
local NOT_STARTED = "The game did not start"
local PLAYER_FOLDER = "Your folder, which keeps your key and the servers you trust:"
local START_RESULT = "The engine's code for it: "
-- The window: in the middle of the screen, a fixed width so long reasons wrap, within the window's
-- padding on either side.
local WIDTH = 520
local PADDING = 8
local MIDDLE = {0.5, 0.5}
-- The devtools panel, in the top right corner, out of the way of the world's middle and of the
-- debug text down the left; under each tool the server does not let the player use, why not.
local DEVTOOLS = "Devtools"
local CORNER = {1, 0}
local INSET = {-16, 16}
local DENIALS: {[types.Denial]: string} = {
    ["not-granted"] = "This server does not grant it to you.",
    ["kind-cannot"] = "Your kind cannot move so.",
}

-- Every screen is the one window, so a screen that follows another stands where it stood.
local function titled(title: string, children: {Node | false}): Node
    return {tag = "window", id = "join", title = title, anchor = MIDDLE, size = {WIDTH, 0}, children = children}
end

local function window(children: {Node | false}): Node
    return titled(TITLE, children)
end

local function text(words: string): Node
    return {tag = "text", text = words, wrap = WIDTH - 2 * PADDING}
end

local function button(id: string, label: string, intent: types.Intent): Node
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
        tag = "toggle", id = tool.id, label = "[" .. tool.key .. "] " .. tool.words, on = tool.on,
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

local function ui(vm: ViewModel): types.Screen
    -- The game did not start, so it joins no server, and the player can only quit.
    if vm.stage == "not-started" then
        return titled(NOT_STARTED, {
            text(vm.startReason or ""),
            if vm.playerFolder then text(PLAYER_FOLDER) else false,
            if vm.playerFolder then text(vm.playerFolder) else false,
            if vm.startResult then text(START_RESULT .. vm.startResult) else false,
            SPACE, QUIT_BUTTON,
        })
    end
    local server = text(vm.address)
    if vm.stage == "connecting" then
        return window({{tag = "text", text = CONNECTING .. vm.address}})
    elseif vm.stage == "declined" then
        return ended({text(DECLINED .. vm.address), if vm.reason then text(vm.reason) else false})
    elseif vm.stage == "failed" then
        return ended({text(FAILED)})
    elseif vm.stage == "trust" then
        return window({
            server, text(NEW_SERVER), text(vm.key or ""),
            SPACE, text(TRUST_ADVICE),
            SPACE, row(button("trust", TRUST, {verb = "trust"}), button("leave", LEAVE, {verb = "leave"})),
        })
    elseif vm.stage == "changed" then
        return ended({
            server, text(CHANGED), text(OFFERED .. (vm.key or "")), text(TRUSTED .. (vm.pinned or "")),
            text(CHANGED_ADVICE),
        }, button("known-server", KNOWN_SERVER, {verb = "known-server"}))
    elseif vm.stage == "untrusted" then
        return ended({server, text(UNTRUSTED)})
    elseif vm.stage == "known-server" then
        return titled(KNOWN_SERVER, {
            server, text(TRUSTING), text(vm.pinned or ""),
            SPACE, text(FORGET_ADVICE),
            SPACE, row(button("forget", FORGET, {verb = "forget"}), button("back", BACK, {verb = "back"})),
        })
    elseif vm.stage == "forgetting" then
        return titled(KNOWN_SERVER, {server, text(FORGETTING)})
    elseif vm.stage == "forgotten" then
        return titled(KNOWN_SERVER, {server, text(FORGOTTEN), SPACE, row(RETRY_BUTTON, QUIT_BUTTON)})
    elseif vm.stage == "known-servers-unusable" then
        return ended({server, text(KNOWN_SERVERS_UNUSABLE), text(KNOWN_SERVERS_ADVICE), text(vm.knownServers or "")})
    elseif vm.stage == "cache-unusable" then
        return ended({server, text(CACHE_UNUSABLE)})
    elseif vm.devtools then
        return devtools(vm.devtools)
    end
    return false
end

local script: types.Script = {ui = ui}
return script
