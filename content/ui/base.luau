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
local CHANGED_ADVICE = "If its operator changed the key, remove the address's line from this file, "
    .. "then try again:"
local UNTRUSTED = "You did not trust this server's key, so the game did not join it."
-- The file of the servers the player trusts is damaged or out of reach: no server can be judged.
local KNOWN_SERVERS = "The game could not read or write the file of the servers you trust, so it "
    .. "cannot tell this server from one posing as it."
local KNOWN_SERVERS_ADVICE = "Repair the file, or remove it to trust each server afresh, then try again:"
-- The window: in the middle of the screen, a fixed width so long reasons wrap, within the window's
-- padding on either side.
local WIDTH = 520
local PADDING = 8
local MIDDLE = {0.5, 0.5}

local function window(children: {Node | false}): Node
    return {tag = "window", id = "join", title = TITLE, anchor = MIDDLE, size = {WIDTH, 0}, children = children}
end

local function text(words: string): Node
    return {tag = "text", text = words, wrap = WIDTH - 2 * PADDING}
end

local function button(id: string, label: string, intent: types.Intent): Node
    return {tag = "button", id = id, label = label, onClick = intent}
end

local SPACE: Node = {tag = "space"}

local function row(first: Node, second: Node): Node
    return {tag = "row", children = {first, second}}
end

-- A screen the join ended at, which offers to try again or quit; up to six lines say why. The
-- script has no table library to join lists with.
local function ended(lines: {Node | false}): Node
    return window({
        lines[1] or false, lines[2] or false, lines[3] or false, lines[4] or false, lines[5] or false,
        lines[6] or false,
        SPACE,
        row(button("retry", RETRY, {verb = "retry"}), button("quit", QUIT, {verb = "quit"})),
    })
end

local function ui(vm: ViewModel): types.Screen
    local server = text(vm.address)
    if vm.stage == "connecting" then
        return window({{tag = "text", text = CONNECTING .. vm.address}})
    elseif vm.stage == "refused" then
        return ended({text(REFUSED .. vm.address), if vm.reason then text(vm.reason) else false})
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
            text(CHANGED_ADVICE), text(vm.knownServers or ""),
        })
    elseif vm.stage == "untrusted" then
        return ended({server, text(UNTRUSTED)})
    elseif vm.stage == "known-servers" then
        return ended({server, text(KNOWN_SERVERS), text(KNOWN_SERVERS_ADVICE), text(vm.knownServers or "")})
    end
    return false
end

local script: types.Script = {ui = ui}
return script
