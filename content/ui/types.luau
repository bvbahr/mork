--!strict
-- What the client gives a UI script and takes back: the view model `ui` is passed, the intents a
-- button emits, and the tree `ui` returns. A script takes its types from here with
--     local types = require("@mork/types")
-- The client's `require` gives back an empty table: the types are for luau-analyze, which fails a
-- script that reads the view model or builds a node otherwise.

-- Where the visit stands: still joining, turned away by the server, ended for another reason, or
-- in the world, where this screen shows nothing.
export type Stage = "connecting" | "refused" | "failed" | "playing"
export type Refusal = "protocol-version" | "worldgen-version" | "structural-content" | "full-content" | "server-full"

export type ViewModel = {
    stage: Stage,
    -- The server being joined, as the player gave it.
    address: string,
    -- Which refusal, and the words the content has for it, when the server turned the player away.
    refusal: Refusal?,
    reason: string?,
    revision: number,
}

export type Intent = {verb: "retry"} | {verb: "quit"}

-- A point of the screen, from 0 to 1 across and down.
export type Anchor = {number}
export type Size = {number}

export type Node =
    {tag: "window", title: string, id: string?, anchor: Anchor?, offset: Size?, size: Size?, children: {Node | false}?}
    | {tag: "text", text: string, wrap: number?}
    | {tag: "button", id: string, label: string, onClick: Intent?, disabled: boolean?}
    | {tag: "row", children: {Node | false}?}
    | {tag: "separator"}
    | {tag: "space", height: number?}

-- What `ui` returns: its windows, or false for nothing on screen. The analyzer does not hold a table
-- written straight into a Screen to the shape of a node, so build nodes in functions that return
-- Node, as the base mod does.
export type Screen = Node | {Node} | false

-- A script ends with `local script: types.Script = {ui = ui}; return script`, so that a `ui` typed
-- against a view model of its own fails to check.
export type Script = {ui: (ViewModel) -> Screen}

return {}
