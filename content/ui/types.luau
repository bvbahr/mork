--!strict
-- What the client gives a UI script and takes back: the view model `ui` is passed, the intents a
-- button or toggle emits, and the tree `ui` returns. A script takes its types from here with
--     local types = require("@mork/types")
-- The client's `require` gives back an empty table: the types are for luau-analyze, which fails a
-- script that reads the view model or builds a node otherwise.

-- A string at runtime, opaque to the analyzer. The phantom field distinguishes the host's
-- words and display data from plain strings, including control ids.
export type Text = {read _display: true}

-- The script's top-level arguments (...). Show the id itself when there is no translation.
-- Patterns maps a translated template to the literal pieces between its {} slots.
export type Translations = {read [string]: Text?}
export type Patterns = {read [Text]: {read [number]: string}?}

-- Where the visit stands: still joining, turned away by the server, ended for another reason, or
-- in the world, where this screen shows nothing. On a server new to the player, they are asked
-- whether to trust its key ("trust"); a server whose key is not the one they trusted at its address
-- is refused ("changed"), as is one they would not trust ("untrusted"). From a changed key the
-- player may turn to what their known servers say of the server ("known-server"), and forget the
-- key they trusted there ("forgetting", then "forgotten"), so that the next join asks them afresh,
-- unless their launcher vouches for the key offered. No server can be judged while the player's known
-- servers file cannot be read or written ("known-servers-unusable"), and no key forgotten. A join ends
-- too when the game cannot use its content cache to hold the server's content ("cache-unusable"). One
-- that began ends when the player joins again from another client, which plays on ("replaced"), or
-- when the content the game holds is not that of the world the server announced ("other-content").
-- Before any of it, the game may not start ("not-started").
export type Stage = "connecting" | "declined" | "failed" | "trust" | "changed" | "untrusted" | "known-server" | "forgetting" | "forgotten" | "known-servers-unusable" | "cache-unusable" | "replaced" | "other-content" | "not-started" | "playing"
export type Decline = "protocol-digest" | "worldgen-version" | "server-full" | "asset-pack-missing" | "content-unusable" | "content-mismatch" | "too-many-actors" | "no-view-distance-fits"
-- Why the game did not start; each is the cause the player is told in content's own words.
export type StartFailure = "key-unreadable" | "no-memory" | "config-error" | "core-not-started" | "cache-unusable" | "key-malformed" | "key-exposed" | "player-folder-not-private" | "gpu-unfit"
-- Why the server does not let the player use a tool: it grants its mode to no player of their
-- standing (devtools.grant), or the player's kind cannot move so.
export type Denial = "not-granted" | "kind-cannot"

-- A tool of the devtools panel, as content names it (client.devtools): its id, which a "tool" intent
-- names, its words and its key; whether the player moves in its mode now; and whether the server
-- lets them, or why not.
export type Tool = {
    id: string,
    words: Text,
    key: Text,
    on: boolean,
    usable: boolean,
    denied: Denial?,
}

-- The devtools panel, while the player has it open: content's tools, in content's order.
export type Devtools = {
    tools: {Tool},
}

-- What keeps the player's view distance short of what they asked for, and the view distance they
-- have, in metres across the ground and up and down.
export type ViewCause = "server" | "memory" | "gpu"
export type ViewNotice = {
    cause: ViewCause,
    horizontal: number,
    vertical: number,
}

-- One view distance of the view settings pane, in metres across the ground and up and down: whether it is the
-- player's choice, whether it can be picked and, when it cannot, what keeps it from them, and whether having it
-- takes a rejoin.
export type DistanceOffer = {
    horizontal: number,
    vertical: number,
    on: boolean,
    usable: boolean,
    rejoins: boolean,
    why: ViewCause?,
}
-- Where each of two coarser steps begins, and where the fog begins, in metres at the view distance in use.
export type CoarseOffer = {
    near: number,
    far: number,
    on: boolean,
}
export type FogOffer = {
    from: number,
    on: boolean,
}

-- The view settings pane, while the player has it open: the offers of each setting, in content's order, and
-- whether closing it rejoins the server.
export type ViewSettings = {
    distances: {DistanceOffer},
    coarse: {CoarseOffer},
    fog: {FogOffer},
    rejoinOwed: boolean,
}

-- What went wrong with the file the player's view settings are kept in, and why, as the game says it.
export type SettingsCause = "unread" | "unwritten"
export type SettingsNotice = {
    cause: SettingsCause,
    why: Text,
}

export type ViewModel = {
    stage: Stage,
    -- The server being joined, as the player gave it; empty at the stage where the game did not
    -- start, as it joins none.
    address: Text,
    -- Which decline, and the words the content has for it, when the server turned the player away.
    decline: Decline?,
    reason: Text?,
    -- The server's key at the stages about it, and the one the player trusted at its address when
    -- that changed, until they forget it, in the text the server's log and the known servers file
    -- give them too.
    key: Text?,
    pinned: Text?,
    -- Where the player's known servers file is, at the stage that asks them to mend it by hand.
    knownServers: Text?,
    -- Why the game did not start, and the words start_failures.json names for it, which
    -- say what the player can do; the player's folder, when it is their key that cannot be used;
    -- and the engine's code for its answer, when the failure is its answer.
    startFailure: StartFailure?,
    startReason: Text?,
    playerFolder: Text?,
    startResult: number?,
    -- The devtools panel, while the player has it open as they play; nil otherwise.
    devtools: Devtools?,
    -- For a while after a join that sees less far than the player asked; nil otherwise.
    viewNotice: ViewNotice?,
    -- The view settings pane, while the player has it open as they play; nil otherwise.
    viewSettings: ViewSettings?,
    -- For a while after the view settings file could not be read or written; nil otherwise.
    settingsNotice: SettingsNotice?,
    -- At the connecting stage, set while the player joins again to change their view distance.
    rejoining: boolean?,
    revision: number,
}

-- A "tool" intent asks for the tool its id names to be switched on or off; a "view_settings" one for the offer at
-- a place, from 1, in one of the pane's lists to be chosen.
export type Intent = {verb: "retry"} | {verb: "quit"} | {verb: "trust"} | {verb: "leave"} | {verb: "known-server"} | {verb: "forget"} | {verb: "back"} | {verb: "tool", tool: string} | {verb: "view_settings", setting: "distance" | "coarse" | "fog", choice: number}

-- A point of the screen, from 0 to 1 across and down.
export type Anchor = {number}
export type Size = {number}

export type Node =
    {tag: "window", title: Text, id: string?, anchor: Anchor?, offset: Size?, size: Size?, children: {Node | false}?}
    | {tag: "text", text: Text, wrap: number?}
    | {tag: "button", id: string?, label: Text, onClick: Intent?, disabled: boolean?}
    | {tag: "toggle", id: string?, label: Text, on: boolean?, onClick: Intent?, disabled: boolean?}
    | {tag: "row", children: {Node | false}?}
    | {tag: "separator"}
    | {tag: "space", height: number?}

-- Build individual windows as Node and lists as Windows. Without the absent tag, the analyzer
-- accepts a malformed single node as a list with no numeric entries, bypassing its field types.
export type Windows = {read tag: nil, [number]: Node}
export type Screen = Node | Windows | false

-- A script ends with `local script: types.Script = {ui = ui}; return script`, so that a `ui` typed
-- against a view model of its own fails to check.
export type Script = {ui: (ViewModel) -> Screen}

return {}
